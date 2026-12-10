use crate::{Secret, SecretKey, SecretStore};
use async_trait::async_trait;
use origin_domain::{AppError, Result};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// File-backed [`SecretStore`] with an in-memory read cache and `0600` permissions on Unix.
///
/// Intended for local development builds (where macOS Keychain prompts on every recompiled
/// debug binary) and headless/CI environments without an unlocked OS credential store.
/// Shipped desktop releases should still use the OS keychain (`SystemSecretStore`).
///
/// All reads after the initial load are served from memory. Writes persist atomically via
/// a sibling temporary file created with owner-only (`0600`) permissions before renaming.
pub struct FileSecretStore {
    path: PathBuf,
    entries: RwLock<Option<HashMap<SecretKey, Secret>>>,
}

impl fmt::Debug for FileSecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSecretStore")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl FileSecretStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            entries: RwLock::new(None),
        }
    }

    /// Path of the backing credentials file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    async fn load_from_disk(&self) -> Result<HashMap<SecretKey, Secret>> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || read_file(&path))
            .await
            .map_err(|error| AppError::internal(format!("secret file load task failed: {error}")))?
    }

    async fn persist_to_disk(&self, entries: &HashMap<SecretKey, Secret>) -> Result<()> {
        let path = self.path.clone();
        let serialized = encode(entries)?;
        tokio::task::spawn_blocking(move || write_file_atomic(&path, &serialized))
            .await
            .map_err(|error| {
                AppError::internal(format!("secret file write task failed: {error}"))
            })?
    }
}

#[async_trait]
impl SecretStore for FileSecretStore {
    async fn get(&self, key: &SecretKey) -> Result<Option<Secret>> {
        if let Some(entries) = self.entries.read().await.as_ref() {
            return Ok(entries.get(key).cloned());
        }

        let mut guard = self.entries.write().await;
        if let Some(entries) = guard.as_ref() {
            return Ok(entries.get(key).cloned());
        }

        let loaded = self.load_from_disk().await?;
        let value = loaded.get(key).cloned();
        *guard = Some(loaded);
        Ok(value)
    }

    async fn set(&self, key: &SecretKey, value: Secret) -> Result<()> {
        let mut guard = self.entries.write().await;
        let entries = match guard.as_mut() {
            Some(entries) => entries,
            None => {
                let loaded = self.load_from_disk().await?;
                guard.insert(loaded)
            }
        };

        let previous = entries.insert(key.clone(), value);
        if let Err(error) = self.persist_to_disk(entries).await {
            match previous {
                Some(old) => {
                    entries.insert(key.clone(), old);
                }
                None => {
                    entries.remove(key);
                }
            }
            return Err(error);
        }

        Ok(())
    }

    async fn delete(&self, key: &SecretKey) -> Result<()> {
        let mut guard = self.entries.write().await;
        let entries = match guard.as_mut() {
            Some(entries) => entries,
            None => {
                let loaded = self.load_from_disk().await?;
                guard.insert(loaded)
            }
        };

        let previous = entries.remove(key);
        if previous.is_none() {
            return Ok(());
        }

        if let Err(error) = self.persist_to_disk(entries).await {
            if let Some(old) = previous {
                entries.insert(key.clone(), old);
            }
            return Err(error);
        }

        Ok(())
    }
}

type DiskFormat = BTreeMap<String, BTreeMap<String, String>>;

fn encode(entries: &HashMap<SecretKey, Secret>) -> Result<Vec<u8>> {
    let mut disk: DiskFormat = BTreeMap::new();
    for (key, value) in entries {
        disk.entry(key.namespace().to_owned())
            .or_default()
            .insert(key.name().to_owned(), value.expose().to_owned());
    }
    serde_json::to_vec_pretty(&disk)
        .map_err(|error| AppError::storage(format!("cannot encode secrets file: {error}")))
}

fn read_file(path: &Path) -> Result<HashMap<SecretKey, Secret>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(HashMap::new());
        }
        Err(error) => {
            return Err(AppError::storage(format!(
                "cannot read secrets file {}: {error}",
                path.display()
            )));
        }
    };

    if bytes.is_empty() {
        return Ok(HashMap::new());
    }

    let disk: DiskFormat = serde_json::from_slice(&bytes).map_err(|error| {
        AppError::storage(format!(
            "cannot parse secrets file {}: {error}",
            path.display()
        ))
    })?;

    let mut entries = HashMap::new();
    for (namespace, names) in disk {
        for (name, value) in names {
            entries.insert(SecretKey::new(namespace.clone(), name), Secret::new(value));
        }
    }
    Ok(entries)
}

fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            AppError::storage(format!(
                "cannot create secrets directory {}: {error}",
                parent.display()
            ))
        })?;
    }

    let suffix = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("credentials.json");
    let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{}.{suffix}", std::process::id()));

    let write_result = (|| -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600))?;
        }

        std::fs::rename(&tmp_path, path)?;
        Ok(())
    })();

    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::storage(format!(
            "cannot write secrets file {}: {error}",
            path.display()
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_credentials_path(label: &str) -> PathBuf {
        let unique = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!(
                "origin-secrets-file-{}-{unique}-{label}",
                std::process::id()
            ))
            .join("credentials.json")
    }

    #[tokio::test]
    async fn secrets_persist_across_store_instances() {
        let path = temp_credentials_path("persist");
        let key = SecretKey::new("dev.origin.test", "oauth.github");

        let first = FileSecretStore::new(&path);
        first
            .set(&key, Secret::new("gho_persisted"))
            .await
            .expect("set");

        let second = FileSecretStore::new(&path);
        let loaded = second.get(&key).await.expect("get").expect("present");
        assert_eq!(loaded.expose(), "gho_persisted");

        let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn credentials_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let path = temp_credentials_path("perms");
        let store = FileSecretStore::new(&path);
        store
            .set(&SecretKey::new("ns", "k"), Secret::new("v"))
            .await
            .expect("set");

        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "credentials file must be mode 0600");

        let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
    }
}
