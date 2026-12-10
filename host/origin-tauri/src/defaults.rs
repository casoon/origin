//! The standard desktop wiring.
//!
//! Products call these from their composition root instead of repeating the same four
//! adapter constructions — and override any single one where they need something else
//! (ADR-0004, "convention by default, explicit override when needed").

#[cfg(any(feature = "http", feature = "sqlite", feature = "keychain"))]
use crate::HostConfig;
use crate::{TauriConfirmationService, TauriNotificationService, TauriOpener};
#[cfg(any(feature = "http", feature = "sqlite"))]
use origin_domain::Result;
#[cfg(feature = "http")]
use origin_http::HttpClient;
#[cfg(feature = "http")]
use origin_http_reqwest::ReqwestHttpClient;
use origin_platform::{ConfirmationService, NotificationService, Opener};
#[cfg(feature = "keychain")]
use origin_secrets::{CachedSecretStore, FileSecretStore, SecretStore};
#[cfg(feature = "keychain")]
use origin_secrets_system::SystemSecretStore;
#[cfg(feature = "sqlite")]
use origin_storage::Storage;
#[cfg(feature = "sqlite")]
use origin_storage_sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::{AppHandle, Runtime};

/// Name of the database file inside the app data directory.
#[cfg(feature = "sqlite")]
const DATABASE_FILE: &str = "origin.sqlite3";

/// Name of the development/headless credentials file inside the app data directory.
#[cfg(feature = "keychain")]
const CREDENTIALS_FILE: &str = "credentials.json";

/// SQLite storage in the platform's app-data directory.
///
/// The directory comes from `origin_platform::paths`, not from Tauri's path resolver:
/// a headless run of the same product has no `AppHandle` and must reach the same
/// database. Two independent derivations of one directory is how a headless mode ends
/// up looking at an empty file.
///
/// The file holds cache, read models and settings only — losing it costs a resync,
/// nothing more (ADR-0008).
#[cfg(feature = "sqlite")]
pub fn storage<R: Runtime>(app: &AppHandle<R>, config: &HostConfig) -> Result<Arc<dyn Storage>> {
    let _ = app;

    let path = origin_platform::paths::data_dir(&config.app_id)?.join(DATABASE_FILE);
    tracing::debug!(path = %path.display(), "opening application database");

    Ok(Arc::new(SqliteStorage::open(path)?))
}

/// Credentials scoped to this product.
///
/// Release builds use the operating system credential store wrapped in
/// [`CachedSecretStore`] so periodic sync loops do not repeatedly hit the OS keychain.
///
/// Debug builds default to [`FileSecretStore`] (`0600` in the app data directory) to
/// avoid repeated macOS Keychain prompts whenever `cargo` recompiles the debug binary.
/// Set `ORIGIN_SYSTEM_KEYCHAIN=1` to test against the real OS keychain in debug builds,
/// or `ORIGIN_FILE_SECRETS=1` to opt into the file store in any build.
#[cfg(feature = "keychain")]
pub fn secret_store(config: &HostConfig) -> Arc<dyn SecretStore> {
    let force_system = env_flag("ORIGIN_SYSTEM_KEYCHAIN");
    let force_file = env_flag("ORIGIN_FILE_SECRETS");

    if force_file || (cfg!(debug_assertions) && !force_system) {
        match origin_platform::paths::data_dir(&config.app_id) {
            Ok(dir) => {
                let path = dir.join(CREDENTIALS_FILE);
                tracing::debug!(
                    path = %path.display(),
                    "using file-backed secret store"
                );
                return Arc::new(FileSecretStore::new(path));
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "cannot resolve app data dir for file secret store; falling back to system keychain"
                );
            }
        }
    }

    tracing::debug!(app_id = %config.app_id, "using cached system secret store");
    Arc::new(CachedSecretStore::new(Arc::new(SystemSecretStore::new(
        config.app_id.clone(),
    ))))
}

#[cfg(feature = "keychain")]
fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false)
}

/// Native notifications.
pub fn notifications<R: Runtime>(app: &AppHandle<R>) -> Arc<dyn NotificationService> {
    Arc::new(TauriNotificationService::new(app.clone()))
}

/// One HTTP client for the whole application.
///
/// The user agent identifies the product and version, which several APIs require and
/// most of them use when they need to contact an integrator about traffic.
#[cfg(feature = "http")]
pub fn http_client<R: Runtime>(
    app: &AppHandle<R>,
    config: &HostConfig,
) -> Result<Arc<dyn HttpClient>> {
    let package = app.package_info();
    let user_agent = format!("{}/{} ({})", package.name, package.version, config.app_id);

    Ok(Arc::new(ReqwestHttpClient::new(user_agent)?))
}

/// Opening external http(s) URLs in the user's browser.
pub fn opener<R: Runtime>(app: &AppHandle<R>) -> Arc<dyn Opener> {
    Arc::new(TauriOpener::new(app.clone()))
}

/// Native confirmation dialog for mutating actions that require human approval (ADR-0029).
pub fn confirmation<R: Runtime>(app: &AppHandle<R>) -> Arc<dyn ConfirmationService> {
    Arc::new(TauriConfirmationService::new(app.clone()))
}
