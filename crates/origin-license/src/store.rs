use async_trait::async_trait;
use origin_domain::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use std::path::PathBuf;
use time::OffsetDateTime;

/// What the application keeps for the whole installation (or practice, or team).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredLicense {
    pub key: Option<String>,
    /// When the trial started; `None` if the store does not keep it (then only the
    /// workstation's own record counts).
    pub trial_started: Option<OffsetDateTime>,
}

/// A change worth recording, e.g. in an audit log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseChange {
    KeySet,
    KeyRemoved,
    WorkstationReleased { name: String },
}

/// Where the license key lives. A single-user application uses [`FileLicenseStore`]; one
/// with several workstations on a shared database keeps it there, so the key is entered
/// once for all of them.
#[async_trait]
pub trait LicenseStore: Debug + Send + Sync + 'static {
    /// The key and the trial's start; starts the trial (keeps now) on first use.
    async fn load(&self) -> Result<StoredLicense>;

    async fn save_key(&self, key: Option<&str>) -> Result<()>;

    /// Called after every change, by `actor`. Nothing by default.
    async fn record(&self, change: LicenseChange, actor: &str) -> Result<()> {
        let _ = (change, actor);
        Ok(())
    }
}

/// A JSON file with the key and the trial's start.
#[derive(Debug, Clone)]
pub struct FileLicenseStore {
    path: PathBuf,
}

impl FileLicenseStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn read(&self) -> FileContent {
        std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write(&self, content: &FileContent) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(content)
            .map_err(|error| AppError::internal(error.to_string()))?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| AppError::storage(error.to_string()))?;
        }
        std::fs::write(&self.path, bytes).map_err(|error| AppError::storage(error.to_string()))
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FileContent {
    key: Option<String>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    trial_started: Option<OffsetDateTime>,
}

#[async_trait]
impl LicenseStore for FileLicenseStore {
    async fn load(&self) -> Result<StoredLicense> {
        let mut content = self.read();
        if content.trial_started.is_none() {
            content.trial_started = Some(OffsetDateTime::now_utc());
            self.write(&content)?;
        }
        Ok(StoredLicense {
            key: content.key.filter(|key| !key.is_empty()),
            trial_started: content.trial_started,
        })
    }

    async fn save_key(&self, key: Option<&str>) -> Result<()> {
        let mut content = self.read();
        content.key = key.map(str::to_owned);
        self.write(&content)
    }
}
