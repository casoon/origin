//! The product's license, on `origin-license` (Origin ADR-0035).
//!
//! The key is entered in the settings and kept in the data directory; the signed license
//! document the license server hands back is checked offline against [`PUBLIC_KEY`].
//! Without a valid document the application is *restricted*. What that means is decided
//! here, by the code that asks — [`LicenseService::ensure_full`] before an operation the
//! restricted mode does not allow, [`LicenseService::unlocks`] for a feature:
//!
//! ```ignore
//! let license = application.require::<LicenseService>()?;
//! license.ensure_full()?;
//! if license.unlocks("export") { /* … */ }
//! ```
//!
//! For a trial, add `.with_trial_days(30)` to the config in [`service`].

use origin_app::Application;
use origin_domain::{AppError, Result};
use origin_http::HttpClient;
use origin_license::{FileLicenseStore, HttpLicenseServer, LicenseConfig};
use std::sync::Arc;

pub use origin_license::{LicenseModule, LicenseService, LicenseStatus, Workstation};

/// This product's tool id at the license server.
const TOOL: &str = "__LICENSE_TOOL__";

/// Who the license's change log names; replace it with the signed-in user once the
/// product has accounts.
pub const ACTOR: &str = "user";

/// What [`PUBLIC_KEY`] holds until you replace it.
const PLACEHOLDER: &str = "REPLACE-WITH-THE-LICENSE-SERVER-PUBLIC-KEY";

/// Replace this with the license server's public key (32 bytes, base64url) before the
/// first run. The application refuses to start while this is the placeholder, rather than
/// accept or reject every license by accident.
const PUBLIC_KEY: &str = PLACEHOLDER;

/// The license service: key in `license.json` and the workstation's own records in
/// `license/`, both in the data directory; the server over the application's one HTTP
/// client.
pub fn service(app_id: &str, http: Arc<dyn HttpClient>) -> Result<Arc<LicenseService>> {
    ensure_public_key(PUBLIC_KEY)?;

    let data_dir = origin_platform::paths::data_dir(app_id)?;
    let config = LicenseConfig::new(TOOL, PUBLIC_KEY, env!("CARGO_PKG_VERSION"));
    let server = Arc::new(HttpLicenseServer::new(http, &config.server));
    let store = Arc::new(FileLicenseStore::new(data_dir.join("license.json")));

    LicenseService::new(config, store, server, data_dir.join("license")).map(Arc::new)
}

/// Reads the stored key and starts the background check that refreshes the license
/// document. Call it once, with the built application, inside the async runtime.
pub async fn start(application: &Application) -> Result<()> {
    let license = application.require::<LicenseService>()?;
    license.load().await?;

    application
        .platform()
        .jobs
        .spawn_exclusive("license", move |ctx| async move {
            origin_license::run_sync_loop(license, ctx.cancelled()).await;
            Ok(())
        })?;
    Ok(())
}

fn ensure_public_key(key: &str) -> Result<()> {
    if key == PLACEHOLDER {
        return Err(AppError::configuration(
            "the license server's public key is not set: replace PUBLIC_KEY in \
             src-tauri/src/license.rs with the key of your license server",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_key_stops_the_application_with_a_message() {
        let error = ensure_public_key(PLACEHOLDER).expect_err("the placeholder was accepted");

        assert!(error.to_string().contains("PUBLIC_KEY"));
        assert!(ensure_public_key("any-other-value").is_ok());
    }
}
