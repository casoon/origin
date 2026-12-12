---
title: Licensing
description: "A license key, a signed offline license document, a trial and a restricted mode against a fixed license server protocol, with origin-license."
order: 6
---

Decision: [ADR-0035](https://github.com/casoon/origin/blob/main/adr/0035-licensing.md).

`origin-license` answers one question everywhere in an application: what may this
installation do right now? The application hardcodes a `LicenseConfig` (tool id, the
license server's public key, an optional trial). The user enters a license key once; the
workstation activates itself with it at the license server and keeps the **signed license
document** it gets back. The document is checked offline (signature, tool, this
workstation, time), so the application works without internet until the document's
`valid_until` and asks for a fresh one from `refresh_after` on. Without a usable document
the application is in its trial for a number of days and then **restricted**; what that
means is the application's decision.

The code blocks below are fragments of an application, not a complete program.

## From zero to a licensed app

### 1. Configure

```rust
use origin_license::{LicenseConfig, LicenseTexts};

let config = LicenseConfig::new("mytool", PUBLIC_KEY, env!("CARGO_PKG_VERSION"))
    .with_trial_days(30)
    .with_texts(LicenseTexts::english());
```

- `"mytool"` is the tool id at the license server; the document must name it.
- `PUBLIC_KEY` is the public half of the server's Ed25519 signing key, 32 bytes base64url.
  It is compiled in.
- `with_trial_days(n)` gives `n` days of full use from the first start. Without it the
  application is restricted until licensed.
- `with_server(url)` replaces the default `https://licenses.casoon.de`;
  `with_check_interval(d)` changes how often the background loop looks (default 15 minutes);
  `with_texts` replaces the few messages people see (German by default,
  `LicenseTexts::english()` is included).

### 2. Choose where the key lives

A `LicenseStore` keeps the key and the start of the trial for the whole installation.

```rust
use origin_license::FileLicenseStore;

let store = Arc::new(FileLicenseStore::new(data_dir.join("license.json")));
```

`FileLicenseStore` suits a single-user application. An application whose workstations share
a database implements the trait itself, so the key is entered once for all of them:

```rust
use origin_license::{LicenseChange, LicenseStore, StoredLicense};

#[async_trait]
impl LicenseStore for DbLicenseStore {
    async fn load(&self) -> Result<StoredLicense> { /* key + trial_started; start the trial on first use */ }
    async fn save_key(&self, key: Option<&str>) -> Result<()> { /* … */ }

    // Optional; does nothing by default.
    async fn record(&self, change: LicenseChange, actor: &str) -> Result<()> {
        // LicenseChange::KeySet | KeyRemoved | WorkstationReleased { name }
        self.audit.write(actor, &change).await
    }
}
```

`record` is the hook for the application's audit log. The workstation's own data (its random
id, the license document, the latest time seen) never goes into the store; it stays in the
directory passed to the service.

### 3. Build the service and run it

```rust
use origin_license::{HttpLicenseServer, LicenseModule, LicenseService, run_sync_loop};

let server = Arc::new(HttpLicenseServer::new(http.clone(), &config.server));
let license = Arc::new(LicenseService::new(config, store, server, data_dir.join("license"))?);
license.load().await?; // reads the key, starts the trial on first use

let application = Application::builder()
    // …
    .module(LicenseModule::new(license.clone()))
    .build()?;

jobs.spawn_exclusive("license-sync", move |ctx| async move {
    run_sync_loop(license, ctx.cancelled()).await;
    Ok(())
})?;
```

`http` is the application's `Arc<dyn HttpClient>` (see [Authentication](https://casoon.github.io/origin/docs/guides/authentication/)).
`LicenseModule` provides the service, so other modules call `require::<LicenseService>()`.
`run_sync_loop` activates or refreshes now and then every `check_interval` until cancelled;
the server is only asked when the document needs it. A failure is logged, never fatal.

### 4. Expose commands and guard the restricted mode

The application decides who may enter a key, so the commands are its own and sit behind its
own permission check:

```rust
#[tauri::command]
pub async fn license_status(state: State<'_, OriginState>) -> Result<LicenseStatus, CommandError> {
    Ok(state.application().require::<LicenseService>()?.status())
}

#[tauri::command]
pub async fn license_set_key(state: State<'_, OriginState>, key: String) -> Result<LicenseStatus, CommandError> {
    let actor = require_admin(&state)?; // the application's own check
    Ok(state.application().require::<LicenseService>()?.set_key(&key, &actor).await?)
}
```

`license_remove_key` (`remove_key(actor)`), `license_workstations` (`workstations()`) and
`license_release` (`release(workstation, actor)`) follow the same shape. The service methods:

| Method | Does |
| --- | --- |
| `status()` | The `LicenseStatus` the settings show |
| `set_key(key, actor)` | Activates with the key; a refused key is not kept |
| `remove_key(actor)` | Gives this workstation's seat back (if the server answers) and forgets the key |
| `workstations()` | The license's workstations, fresh from the server |
| `release(id, actor)` | Removes another workstation, e.g. the old computer |

Where the restricted mode applies, ask before doing the work:

```rust
license.ensure_full()?;               // licensed or in the trial; else AppError::Permission
license.ensure_feature("export")?;    // same, plus: the license must unlock "export"
if license.unlocks("export") { /* offer the button */ }
```

What is reserved for licensed use, and what stays available when restricted, is the
application's decision. `origin-license` only answers. The refusal carries
`LicenseTexts::restricted` or `feature_missing`.

### 5. Add the panel

`LicensePanel` from `@casoon/origin-ui` shows the status, takes the key and lists the
workstations. The application hands it its commands as a `LicenseApi`:

```ts
import type { LicenseApi } from "@casoon/origin-client";
import { command } from "@casoon/origin-client";
import { LicensePanel } from "@casoon/origin-ui";

const api: LicenseApi = {
  status: () => command("license_status"),
  setKey: (key) => command("license_set_key", { key }),
  removeKey: () => command("license_remove_key"), // optional
  workstations: () => command("license_workstations"),
  release: (workstation) => command("license_release", { workstation }),
};
```

```svelte
<LicensePanel {api} description="After 30 days without a license, exporting is switched off." />
```

Further props: `keyPlaceholder`, `confirm` (asked before a workstation is released;
`window.confirm` by default) and `locale` (`de-DE` by default).

## How the app behaves

`LicenseService::access()` is one of three values:

| `Access` | Meaning |
| --- | --- |
| `Licensed` | A valid document for this workstation |
| `Trial` | No document, within the trial: everything works |
| `Restricted` | No document and no (more) trial: the application's reduced mode |

- **Offline.** A document counts until `valid_until` (and `expires_on`, its last day of use).
  Signature, tool and workstation id are checked when it is loaded; the time on every call.
- **Refresh.** From `refresh_after` on, `sync()` asks for a fresh document. If the server
  cannot be reached (offline, 5xx) nothing changes and the old document keeps counting.
  A refusal ends the license on this workstation and sets `LicenseStatus::problem`. If the
  workstation was only removed from the license, `sync()` tries to take a seat again.
- **Features.** A document may list what it unlocks. `unlocks(feature)` is `true` for
  everything in the trial, for nothing when restricted, and with a license for what the list
  names. A document **without** a `features` list unlocks everything.
- **Versions.** A document may cap the application version with `max_version` (`"1"` is
  every 1.x, `"1.4"` up to 1.4.x; no cap: every version; no lower bound). A version beyond
  the cap is not licensed: the workstation falls back to the trial, or restricted, and
  `LicenseStatus::problem` names the cap (`LicenseTexts::version_not_covered`). A
  non-numeric version (a development build) is always covered. An upgrade is a change on
  the server; the key stays.
- **End of the license.** `LicenseStatus::expires_in_days` counts the days to `expires_on`;
  `LicensePanel` warns from 30 days on. After the end the application is restricted.
- **Major versions.** Recommended: a new major version has its own data store and starts with
  demo data, the old version keeps running, and moving data is an explicit import the user
  starts. Decision: [ADR-0037](https://github.com/casoon/origin/blob/main/adr/0037-license-validity-and-versions.md).
- **Seats.** A workstation beyond the license's seats works until `overbooked_until`; the
  status and `Workstation::overbooked_until` show it.
- **Key.** `set_key` strips whitespace and upper-cases the key before it goes anywhere.
- **Clock turned back.** The workstation remembers the latest time it has seen. If the
  clock is more than 36 hours earlier, license and trial are suspended and
  `LicenseStatus::problem` says so.
- **Trial.** The shared store keeps the start of the trial; the workstation directory keeps
  its own record. The earlier of the two counts, so emptying the shared store does not start
  a new trial. The trial's last day is `started + days - 1`.
- **Updates.** `update_credential()` returns the raw document while it counts, e.g. as a
  bearer token for an update host; `updates_until` limits which releases are offered.

What is deliberately **not** protected: the public key is compiled in and the checks run
inside the application. Anyone who patches the binary gets around all of it. The aim is to
make that more effort than the license costs.

## The license server protocol v1

`HttpLicenseServer` sends `POST {server}/v1/{call}` with a JSON body and
`accept: application/json`:

| Call | Does |
| --- | --- |
| `activate` | Takes a seat for this workstation with the key; answers a document |
| `refresh` | A fresh document for an activated workstation |
| `deactivate` | Gives this workstation's seat back |
| `release` | Removes the workstation named in `workstation` from the license |

Request (`ServerRequest`):

```json
{
  "tool": "mytool",
  "key": "MYTOOL-XXXX-XXXX-XXXX-XXXX",
  "device_id": "random uuid, made once per workstation",
  "device_name": "the computer's name",
  "app_version": "1.2.3",
  "workstation": null
}
```

`workstation` is only set for `release`. `device_name`, `app_version` and `workstation` may
be `null`.

Answers:

- **2xx:** `{ "document": "…", "workstations": [ … ] }`. Both are optional for the protocol;
  `activate` and `refresh` need the document.
- **4xx, a refusal:** `{ "error": "<code>", "message": "<for people>", "workstations": [ … ] }`.
  Codes include `unknown_key`, `revoked`, `expired`, `seats_exhausted` and `not_activated`;
  the client does not branch on them, it shows `message` (or `LicenseTexts::refused`).
- **5xx or no answer:** an error; the workstation's state is unchanged.

A workstation entry is `{ id, name, app_version, activated_at, last_seen_at,
overbooked_until, this }`. It is only for showing and is not signed.

The document is `base64url(JSON).base64url(Ed25519 signature over the JSON bytes)`, both
without padding. The JSON has `license_id`, `tool`, `customer`, `device_id`, `seats`,
`expires_on` and `updates_until` (`YYYY-MM-DD` or `null`), `refresh_after` and `valid_until`
(RFC 3339), and optionally `overbooked_until`, `features` and `max_version`. Unknown fields (the server
also sends `v` and `issued_at`) are ignored.

To move or replace the server, change `LicenseConfig::with_server`, or implement the
`LicenseServer` port (`async fn send(&self, call: Call, request: &ServerRequest) -> Result<Reply>`)
and pass that to `LicenseService::new`. Nothing else in the application changes. Changes to
the protocol stay compatible with v1 (new fields are optional) or arrive as `/v2`.

## Testing

`MockHttpClient` (`origin-http` with the `testing` feature) queues the server's answers; the
test signs a document with its own key and passes the matching public key in the config.
`crates/origin-license/tests/service.rs` is the full example. `ed25519-dalek`, `base64`,
`uuid` and `time` are dev-dependencies.

```rust
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signer, SigningKey};
use origin_http::testing::MockHttpClient;

const SECRET: [u8; 32] = [7; 32];

fn sign(payload: &serde_json::Value) -> String {
    let payload = payload.to_string();
    let signature = SigningKey::from_bytes(&SECRET).sign(payload.as_bytes());
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(payload),
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    )
}

let public_key = URL_SAFE_NO_PAD.encode(SigningKey::from_bytes(&SECRET).verifying_key().as_bytes());
let config = LicenseConfig::new("demo", public_key, "1.0.0").with_trial_days(30);
let http = Arc::new(MockHttpClient::new());
let server = Arc::new(HttpLicenseServer::new(http.clone(), &config.server));
let service = LicenseService::new(config, store, server, dir)?;
service.load().await?;

// The workstation's id is made on its first call; let that one be refused to learn it.
http.push_json(404, r#"{"error":"unknown_key","message":"Unknown."}"#);
let _ = service.set_key("x", "admin").await;
let device_id = std::fs::read_to_string(dir.join("device-id"))?;
let document = sign(&serde_json::json!({
    "license_id": "lic-1", "tool": "demo", "customer": "Example Ltd", "device_id": device_id,
    "seats": 3, "expires_on": null, "updates_until": null,
    "refresh_after": "2030-01-01T00:00:00Z", "valid_until": "2030-02-01T00:00:00Z",
}));
http.push_json(200, &serde_json::json!({ "document": document }).to_string());
service.set_key("demo-aaaa-bbbb", "admin").await?;
assert_eq!(service.access(), Access::Licensed);
```

The document is bound to the workstation, whose id (`<dir>/device-id`) only exists after the
first call; hence the refused call above, as in the test file. A transport failure is queued
with `push_error`. For a store, a small in-memory implementation of `LicenseStore` (as in the
test file) is enough to assert on the recorded `LicenseChange`s.
