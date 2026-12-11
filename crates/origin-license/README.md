# origin-license

Licensing for Origin applications: license key, signed offline license document, trial and
restricted mode, against a fixed license server protocol.

Part of [Origin](https://github.com/casoon/origin), a Rust/Tauri platform for building
desktop applications from a shared set of domain crates. See the workspace
[documentation](https://github.com/casoon/origin/tree/main/docs) for how the pieces fit
together, and [ADR-0035](https://github.com/casoon/origin/blob/main/adr/0035-licensing.md)
for the design.

## Example

```rust,ignore
use origin_license::{
    Access, FileLicenseStore, HttpLicenseServer, LicenseConfig, LicenseModule, LicenseService,
};
use std::sync::Arc;

let config = LicenseConfig::new("mytool", PUBLIC_KEY, env!("CARGO_PKG_VERSION"))
    .with_trial_days(30);
let server = Arc::new(HttpLicenseServer::new(http.clone(), &config.server));
let store = Arc::new(FileLicenseStore::new(data_dir.join("license.json")));
let license = Arc::new(LicenseService::new(config, store, server, data_dir.join("license"))?);
license.load().await?;

// Settings → License
license.set_key("MYTOOL-XXXX-XXXX-XXXX-XXXX", "user").await?;

// Before what the restricted mode does not allow
license.ensure_full()?;
if license.unlocks("export") { /* … */ }

// Refresh in the background (Origin's job runner)
origin_license::run_sync_loop(license.clone(), cancelled).await;
```

Register `LicenseModule::new(license)` with the `ApplicationBuilder` so other modules can
`require::<LicenseService>()`. On the frontend, `LicensePanel` from `@casoon/origin-ui`
shows the status, takes the key and lists the license's workstations.

## Stability

Pre-1.0. Public types may still change between minor versions; the license server protocol
(version 1) does not.
