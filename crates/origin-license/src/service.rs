use crate::config::LicenseConfig;
use crate::document::{LicenseDocument, verifying_key};
use crate::local::Local;
use crate::server::{Call, LicenseServer, Reply, ServerRequest, Workstation};
use crate::store::{LicenseChange, LicenseStore};
use ed25519_dalek::VerifyingKey;
use origin_domain::{AppError, ErrorKind, Result};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use time::{Duration, OffsetDateTime};

/// How far the clock may go back before it counts as turned back (time zone changes,
/// a corrected clock).
const CLOCK_TOLERANCE: Duration = Duration::hours(36);

/// What this installation may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// A valid license document for this workstation.
    Licensed,
    /// No license, within the trial: everything works.
    Trial,
    /// No license and no (more) trial: the application's restricted mode.
    Restricted,
}

/// What the settings show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LicenseStatus {
    pub access: Access,
    pub customer: Option<String>,
    pub seats: Option<i64>,
    pub expires_on: Option<String>,
    pub updates_until: Option<String>,
    /// The highest application version the license covers; `None`: every version.
    pub max_version: Option<String>,
    /// Days until `expires_on` (0: the last day), for a reminder; `None` without an end.
    pub expires_in_days: Option<i64>,
    /// This workstation is beyond the license's seats and works until then.
    pub overbooked_until: Option<String>,
    /// What the license unlocks; `None`: everything.
    pub features: Option<Vec<String>>,
    /// Last day of the trial.
    pub trial_ends_on: Option<String>,
    pub trial_days_left: Option<i64>,
    pub key_present: bool,
    /// Why a present key does not license this workstation, for people.
    pub problem: Option<String>,
}

#[derive(Debug, Default)]
struct State {
    /// The raw document and its payload, only once signature, tool and workstation held.
    document: Option<(String, LicenseDocument)>,
    problem: Option<String>,
    key: Option<String>,
    trial_started: Option<OffsetDateTime>,
    /// The latest time this workstation has seen.
    seen: Option<OffsetDateTime>,
    workstations: Vec<Workstation>,
}

/// The license of one installation; see the crate documentation.
pub struct LicenseService {
    config: LicenseConfig,
    public_key: VerifyingKey,
    store: Arc<dyn LicenseStore>,
    server: Arc<dyn LicenseServer>,
    local: Local,
    state: RwLock<State>,
}

impl std::fmt::Debug for LicenseService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LicenseService")
            .field("tool", &self.config.tool)
            .field("dir", &self.local.dir())
            .finish_non_exhaustive()
    }
}

impl LicenseService {
    /// `dir` is this workstation's own: its id and license document live there.
    pub fn new(
        config: LicenseConfig,
        store: Arc<dyn LicenseStore>,
        server: Arc<dyn LicenseServer>,
        dir: PathBuf,
    ) -> Result<Self> {
        let service = Self {
            public_key: verifying_key(&config.public_key)?,
            config,
            store,
            server,
            local: Local::new(dir),
            state: RwLock::new(State::default()),
        };
        if let Some(raw) = service.local.document() {
            match service.check(&raw) {
                Ok(document) => service.write_state(|state| state.document = Some((raw, document))),
                Err(error) => tracing::warn!(%error, "stored license document not usable"),
            }
        }
        let seen = service.local.seen();
        service.write_state(|state| state.seen = seen);
        Ok(service)
    }

    pub fn config(&self) -> &LicenseConfig {
        &self.config
    }

    /// Reads the key and the trial's start from the store (starting the trial on first use)
    /// and notes the current time as seen.
    pub async fn load(&self) -> Result<()> {
        let stored = self.store.load().await?;
        let trial_started = self.local.trial_started(stored.trial_started)?;
        let now = OffsetDateTime::now_utc();
        if !self.clock_back(now) {
            self.local.see(now)?;
        }
        let seen = self.local.seen();
        self.write_state(|state| {
            state.key = stored.key;
            state.trial_started = Some(trial_started);
            state.seen = seen;
        });
        Ok(())
    }

    pub fn access(&self) -> Access {
        self.status().access
    }

    pub fn is_licensed(&self) -> bool {
        self.access() == Access::Licensed
    }

    /// The license as it stands on this workstation now.
    pub fn status(&self) -> LicenseStatus {
        let now = OffsetDateTime::now_utc();
        let clock_back = self.clock_back(now);
        let state = self.state.read().expect("license state poisoned");
        let key_present = state.key.is_some();
        if !clock_back
            && let Some((_, document)) = state.document.as_ref().filter(|(_, document)| {
                document.usable_at(now) && document.covers_version(&self.config.app_version)
            })
        {
            return LicenseStatus {
                access: Access::Licensed,
                customer: Some(document.customer.clone()),
                seats: document.seats,
                expires_on: document.expires_on.clone(),
                updates_until: document.updates_until.clone(),
                max_version: document.max_version.clone(),
                expires_in_days: document
                    .expires_on
                    .as_deref()
                    .and_then(crate::document::day)
                    .map(|last| (last - now.date()).whole_days()),
                overbooked_until: document.overbooked_until.clone(),
                features: document.features.clone(),
                trial_ends_on: None,
                trial_days_left: None,
                key_present,
                problem: None,
            };
        }
        let trial = self.config.trial_days.map(|days| {
            let started = state.trial_started.unwrap_or(now);
            let ends_on = started.date() + Duration::days(days - 1);
            let left = if clock_back {
                0
            } else {
                ((ends_on - now.date()).whole_days() + 1).max(0)
            };
            (ends_on, left)
        });
        let in_trial = trial.is_some_and(|(_, left)| left > 0);
        LicenseStatus {
            access: if in_trial {
                Access::Trial
            } else {
                Access::Restricted
            },
            customer: None,
            seats: None,
            expires_on: None,
            updates_until: None,
            max_version: None,
            expires_in_days: None,
            overbooked_until: None,
            features: None,
            trial_ends_on: trial.map(|(ends_on, _)| ends_on.to_string()),
            trial_days_left: trial.map(|(_, left)| left),
            key_present,
            problem: if clock_back {
                Some(self.config.texts.clock_back.clone())
            } else if let Some(cap) = state
                .document
                .as_ref()
                .filter(|(_, document)| {
                    document.usable_at(now) && !document.covers_version(&self.config.app_version)
                })
                .and_then(|(_, document)| document.max_version.as_deref())
            {
                Some(
                    self.config
                        .texts
                        .version_not_covered
                        .replace("{version}", cap),
                )
            } else {
                state.problem.clone()
            },
        }
    }

    /// Refuses what the restricted mode does not allow: licensed or in the trial passes.
    pub fn ensure_full(&self) -> Result<()> {
        match self.access() {
            Access::Licensed | Access::Trial => Ok(()),
            Access::Restricted => Err(AppError::Permission(self.config.texts.restricted.clone())),
        }
    }

    /// Whether `feature` may be used: during the trial everything, with a license what it
    /// unlocks, restricted nothing.
    pub fn unlocks(&self, feature: &str) -> bool {
        match self.access() {
            Access::Trial => true,
            Access::Restricted => false,
            Access::Licensed => self
                .state
                .read()
                .expect("license state poisoned")
                .document
                .as_ref()
                .is_some_and(|(_, document)| document.unlocks(feature)),
        }
    }

    /// Refuses `feature` unless [`Self::unlocks`] allows it.
    pub fn ensure_feature(&self, feature: &str) -> Result<()> {
        if self.unlocks(feature) {
            return Ok(());
        }
        let text = match self.access() {
            Access::Licensed => &self.config.texts.feature_missing,
            _ => &self.config.texts.restricted,
        };
        Err(AppError::Permission(text.clone()))
    }

    /// The raw document while it counts — e.g. as bearer token for the update host.
    pub fn update_credential(&self) -> Option<String> {
        if !self.is_licensed() {
            return None;
        }
        self.state
            .read()
            .expect("license state poisoned")
            .document
            .as_ref()
            .map(|(raw, _)| raw.clone())
    }

    /// Activates this workstation with `key` and, if the server agrees, keeps the key. A
    /// refused key is not kept.
    pub async fn set_key(&self, key: &str, actor: &str) -> Result<LicenseStatus> {
        let key = key.split_whitespace().collect::<String>().to_uppercase();
        if key.is_empty() {
            return Err(AppError::validation(self.config.texts.empty_key.clone()));
        }
        self.request(Call::Activate, &key).await?;
        self.store.save_key(Some(&key)).await?;
        self.store.record(LicenseChange::KeySet, actor).await?;
        self.write_state(|state| state.key = Some(key));
        Ok(self.status())
    }

    /// Gives this workstation's seat back (if the server is reachable) and forgets the key.
    pub async fn remove_key(&self, actor: &str) -> Result<LicenseStatus> {
        let key = self
            .state
            .read()
            .expect("license state poisoned")
            .key
            .clone();
        if let Some(key) = key
            && let Err(error) = self.call(Call::Deactivate, &key, None).await
        {
            tracing::warn!(%error, "license seat not given back");
        }
        self.local.set_document(None)?;
        self.store.save_key(None).await?;
        self.store.record(LicenseChange::KeyRemoved, actor).await?;
        self.write_state(|state| {
            state.key = None;
            state.document = None;
            state.problem = None;
            state.workstations.clear();
        });
        Ok(self.status())
    }

    /// The license's workstations, fresh from the server (this one refreshes on the way).
    /// A refusal still lists them — it is why they matter; without the server, the last list.
    pub async fn workstations(&self) -> Result<Vec<Workstation>> {
        self.load().await?;
        let (key, has_document) = {
            let state = self.state.read().expect("license state poisoned");
            (state.key.clone(), state.document.is_some())
        };
        let Some(key) = key else {
            return Ok(Vec::new());
        };
        let call = if has_document {
            Call::Refresh
        } else {
            Call::Activate
        };
        match self.request(call, &key).await {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::Permission => {
                if call == Call::Refresh {
                    let _ = self.request(Call::Activate, &key).await;
                }
            }
            Err(error) => tracing::warn!(%error, "license workstations not refreshed"),
        }
        Ok(self.workstation_list())
    }

    /// Removes another workstation from the license, so its seat is free (the old computer
    /// after a move). Only a workstation holding the license may.
    pub async fn release(&self, workstation: &str, actor: &str) -> Result<Vec<Workstation>> {
        self.load().await?;
        let key = self
            .state
            .read()
            .expect("license state poisoned")
            .key
            .clone()
            .ok_or_else(|| AppError::validation(self.config.texts.no_key.clone()))?;
        let name = self
            .workstation_list()
            .into_iter()
            .find(|entry| entry.id == workstation)
            .map(|entry| entry.name.unwrap_or(entry.id))
            .unwrap_or_else(|| workstation.to_owned());
        match self.call(Call::Release, &key, Some(workstation)).await? {
            Reply::Granted { .. } => {}
            Reply::Refused { message, .. } => {
                return Err(AppError::Permission(
                    message.unwrap_or_else(|| self.config.texts.refused.clone()),
                ));
            }
        }
        self.store
            .record(LicenseChange::WorkstationReleased { name }, actor)
            .await?;
        Ok(self.workstation_list())
    }

    /// Activates or refreshes as needed: at start and then every `check_interval`.
    pub async fn sync(&self) -> Result<()> {
        self.load().await?;
        let (key, current) = {
            let state = self.state.read().expect("license state poisoned");
            (state.key.clone(), state.document.clone())
        };
        let Some(key) = key else {
            return Ok(());
        };
        let now = OffsetDateTime::now_utc();
        match current {
            Some((_, document)) if document.usable_at(now) => {
                if !document.refresh_due(now) {
                    return Ok(());
                }
                match self.request(Call::Refresh, &key).await {
                    // Removed from the license: take a seat again if there is one.
                    Err(error) if error.kind() == ErrorKind::Permission => {
                        self.request(Call::Activate, &key).await.map(|_| ())
                    }
                    other => other.map(|_| ()),
                }
            }
            _ => self.request(Call::Activate, &key).await.map(|_| ()),
        }
    }

    /// Activate or refresh. A document is kept; a refusal ends the license on this
    /// workstation and says why; no answer changes nothing.
    async fn request(&self, call: Call, key: &str) -> Result<LicenseDocument> {
        let raw = match self.call(call, key, None).await? {
            Reply::Granted {
                document: Some(raw),
                ..
            } => raw,
            Reply::Granted { document: None, .. } => {
                return Err(AppError::ExternalService(
                    "license answer without document".into(),
                ));
            }
            Reply::Refused { message, .. } => {
                let message = message.unwrap_or_else(|| self.config.texts.refused.clone());
                self.local.set_document(None)?;
                self.write_state(|state| {
                    state.document = None;
                    state.problem = Some(message.clone());
                });
                return Err(AppError::Permission(message));
            }
        };
        let document = self.check(&raw)?;
        self.local.set_document(Some(&raw))?;
        self.write_state(|state| {
            state.document = Some((raw, document.clone()));
            state.problem = None;
        });
        Ok(document)
    }

    /// One call to the server; the workstation list of any answer is kept.
    async fn call(&self, call: Call, key: &str, workstation: Option<&str>) -> Result<Reply> {
        let request = ServerRequest {
            tool: self.config.tool.clone(),
            key: key.to_owned(),
            device_id: self.local.device_id()?,
            device_name: Some(device_name()),
            app_version: Some(self.config.app_version.clone()),
            workstation: workstation.map(str::to_owned),
        };
        let reply = self.server.send(call, &request).await?;
        if let Some(workstations) = reply.workstations() {
            let workstations = workstations.clone();
            self.write_state(|state| state.workstations = workstations);
        }
        Ok(reply)
    }

    /// Signature, tool and workstation; the time is judged by [`LicenseDocument::usable_at`].
    fn check(&self, raw: &str) -> Result<LicenseDocument> {
        let invalid = || AppError::validation(self.config.texts.invalid_document.clone());
        let document = LicenseDocument::verify(raw, &self.public_key).ok_or_else(invalid)?;
        if document.tool != self.config.tool || document.device_id != self.local.device_id()? {
            return Err(invalid());
        }
        Ok(document)
    }

    /// The clock is well before a time this workstation has already seen: a document's or
    /// the trial's time would not mean anything.
    fn clock_back(&self, now: OffsetDateTime) -> bool {
        self.state
            .read()
            .expect("license state poisoned")
            .seen
            .is_some_and(|seen| now + CLOCK_TOLERANCE < seen)
    }

    fn workstation_list(&self) -> Vec<Workstation> {
        self.state
            .read()
            .expect("license state poisoned")
            .workstations
            .clone()
    }

    fn write_state(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.write().expect("license state poisoned"));
    }
}

/// The computer's name, for the license's workstation list.
pub fn device_name() -> String {
    std::process::Command::new("hostname")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Arbeitsplatz".to_owned())
}

/// Calls [`LicenseService::sync`] now and then every `check_interval` until `cancelled`.
pub async fn run_sync_loop(
    service: Arc<LicenseService>,
    cancelled: impl std::future::Future<Output = ()>,
) {
    let interval = service.config.check_interval;
    tokio::pin!(cancelled);
    loop {
        if let Err(error) = service.sync().await {
            tracing::warn!(%error, "license check failed");
        }
        tokio::select! {
            () = &mut cancelled => return,
            () = tokio::time::sleep(interval) => {}
        }
    }
}
