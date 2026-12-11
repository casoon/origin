//! What a workstation keeps for itself, in its own data directory: its id (the seat it
//! takes), the license document, the latest time it has seen and its own record of the
//! trial's start (so emptying the shared store does not start a new trial).

use origin_domain::{AppError, Result};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const DEVICE_FILE: &str = "device-id";
const DOCUMENT_FILE: &str = "license.txt";
const CLOCK_FILE: &str = "seen";
const TRIAL_FILE: &str = "trial";

#[derive(Debug, Clone)]
pub(crate) struct Local {
    dir: PathBuf,
}

impl Local {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// A random id, made once.
    pub(crate) fn device_id(&self) -> Result<String> {
        if let Some(id) = self.read(DEVICE_FILE) {
            return Ok(id);
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.write(DEVICE_FILE, &id)?;
        Ok(id)
    }

    pub(crate) fn document(&self) -> Option<String> {
        self.read(DOCUMENT_FILE)
    }

    pub(crate) fn set_document(&self, raw: Option<&str>) -> Result<()> {
        match raw {
            Some(raw) => self.write(DOCUMENT_FILE, raw),
            None => {
                let _ = std::fs::remove_file(self.dir.join(DOCUMENT_FILE));
                Ok(())
            }
        }
    }

    pub(crate) fn seen(&self) -> Option<OffsetDateTime> {
        self.instant(CLOCK_FILE)
    }

    /// Keeps `now` as the latest time seen, unless a later one is kept already.
    pub(crate) fn see(&self, now: OffsetDateTime) -> Result<()> {
        if self.seen().is_some_and(|seen| seen >= now) {
            return Ok(());
        }
        self.write_instant(CLOCK_FILE, now)
    }

    /// The earlier of the kept start and `shared`; keeps it.
    pub(crate) fn trial_started(&self, shared: Option<OffsetDateTime>) -> Result<OffsetDateTime> {
        let own = self.instant(TRIAL_FILE);
        let started = match (own, shared) {
            (Some(own), Some(shared)) => own.min(shared),
            (Some(own), None) => own,
            (None, Some(shared)) => shared,
            (None, None) => OffsetDateTime::now_utc(),
        };
        if own != Some(started) {
            self.write_instant(TRIAL_FILE, started)?;
        }
        Ok(started)
    }

    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(name))
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
    }

    fn instant(&self, name: &str) -> Option<OffsetDateTime> {
        OffsetDateTime::parse(&self.read(name)?, &Rfc3339).ok()
    }

    fn write_instant(&self, name: &str, at: OffsetDateTime) -> Result<()> {
        let text = at
            .format(&Rfc3339)
            .map_err(|error| AppError::internal(error.to_string()))?;
        self.write(name, &text)
    }

    fn write(&self, name: &str, text: &str) -> Result<()> {
        std::fs::create_dir_all(&self.dir)
            .and_then(|()| std::fs::write(self.dir.join(name), text))
            .map_err(|error| AppError::storage(format!("license file {name} not written: {error}")))
    }
}
