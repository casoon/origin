# Changelog

All notable changes to Origin are listed here. Origin follows
[Semantic Versioning](https://semver.org/) as specified in
[ADR-0033](adr/0033-semver-policy.md): while it is 0.x, a minor version may change the
public API. All `origin-*` crates and both npm packages share one version and are released
together.

## [Unreleased]

### Changed

- **Pages:** the project site uses the current shared theme (0.30.2).


## [0.6.0] - 2026-12-12

### Added

- **CLI:** `origin new <slug> --license <tool>` scaffolds a licensable application: `origin-license` wired into the composition root (`src-tauri/src/license.rs` with the tool id and a public-key placeholder the app refuses to start with), the `license_*` commands, and a settings view with `LicensePanel`; without the flag the project is unchanged.
- **Docs:** guide [Licensing](https://casoon.github.io/origin/docs/guides/licensing/) — from a `LicenseConfig` to a licensed application with `origin-license`, the application's behaviour, license server protocol v1 and testing.
- **License:** `max_version` caps the application version a license covers; a newer version falls back to the trial and says why. `LicenseStatus.expires_in_days` and `LicensePanel` announce the end of a license. Details: [ADR-0037](https://github.com/casoon/origin/blob/main/adr/0037-license-validity-and-versions.md).

### Changed

- **License:** `LicenseTexts` has a new field `version_not_covered`, `LicenseStatus` the fields `max_version` and `expires_in_days`; code that builds either by hand must add them.

## [0.5.0] - 2026-12-11

### Breaking

- **Errors:** `ErrorContract` has a new field `conflicts`, and its `message` is the sentence for people (`AppError::human_message`) without the English category prefix; logs and MCP tool results keep the prefixed form. Details: [ADR-0036](https://github.com/casoon/origin/blob/main/adr/0036-conflicts-and-messages-for-people.md).

### Added

- **License:** new crate `origin-license` — license key, signed offline license document, trial and restricted mode, optional feature list, workstation list and release, against the license server protocol version 1 (address configurable). Details: [ADR-0035](https://github.com/casoon/origin/blob/main/adr/0035-licensing.md).
- **Errors:** `ErrorKind::Conflict` (`AppError::conflict`) for data changed in the meantime, and `AppError::validation_conflicts` with a list of `ErrorConflict { kind, message }` that reaches the frontend as `OriginError.conflicts` / `hasConflict(kind)`.
- **UI:** `LicensePanel` in `@casoon/origin-ui` for an application's settings, a `conflict` headline in `ErrorState`; `@casoon/origin-client` has the matching `LicenseStatus`, `Workstation` and `LicenseApi` types.

### Changed

- **xtask:** `generate` and `validate` skip `.claude` directories (agent worktrees).
- **Pages:** the project site uses the current shared theme (0.27.0).
- **Pages:** the footer links the matching CASOON service page.
- **Pages:** the start page has a German version under `/de/`, and its counts of crates, rules, ADRs and security profiles are read from the repository at build time.

## [0.4.0] - 2026-12-10

### Breaking

- **AI:** removed `origin-ai` (trait-only port with no provider adapter and no active product consumer; will only return if real products establish a shared shape under ADR-0009).

### Added

- **Host:** `TauriConfirmationService` (`origin_tauri::defaults::confirmation`) showing a native OS confirmation dialog via `tauri-plugin-dialog` for mutating actions (such as `Commit`/`Delete` MCP tools); fails closed on close, timeout, or when no window is open.
- **Host:** optional default-on adapter features on `origin-tauri` (`http`, `sqlite`, `keychain`) so local-first apps can opt out of `reqwest`/`rustls`/`aws-lc-sys`, bundled SQLite, or OS keyring when unused.
- **Secrets:** `CachedSecretStore` (in-memory read cache for any `SecretStore`) and `FileSecretStore` (`0600` JSON file with atomic writes and in-memory cache) in `origin-secrets`.
- **Docs:** ADR-0033 (semver policy for platform crates), ADR-0034 (update execution and ownership), reading order and binding rules in `docs/index.md` and the template README, and MCP tool description review conventions in the AI integration guide.

### Changed

- **Host:** `origin_tauri::defaults::secret_store` wraps `SystemSecretStore` in `CachedSecretStore` in release builds and defaults to `FileSecretStore` in debug builds (overridable via `ORIGIN_SYSTEM_KEYCHAIN=1` / `ORIGIN_FILE_SECRETS=1`), eliminating repeated macOS Keychain prompts on recompiled dev binaries.
- **Publishing:** a `vX.Y.Z` tag publishes the crates to crates.io from a release workflow through Trusted Publishing, after approval in the `crates-io` environment. Details: [Publishing](https://casoon.github.io/origin/docs/lifecycle/publishing/).
- **Pages:** the project site uses the current shared theme (0.23.2).

### Fixed

- **Dependencies:** removed unused workspace and crate dependencies across the workspace (#72) and updated `Cargo.lock` to resolve all `cargo audit` advisories while keeping MSRV 1.89.
- **Docs:** the README, the [crate reference](https://casoon.github.io/origin/docs/reference/crates/) and the project site state the current release and list `origin-kit`.

## [0.3.1] - 2026-11-09

### Changed

- **Platform:** the minimum supported Rust version is 1.89 (was 1.88); `rusqlite` 0.41 needs it. Generated projects declare it too.

### Fixed

- **CLI:** `origin new` scaffolds against the current minor (0.3) instead of 0.2: `CURRENT_VERSION` was not moved with the 0.3.0 release. Details: [Publishing](https://casoon.github.io/origin/docs/lifecycle/publishing/).

### Security

- **Storage:** `origin-storage-sqlite` bundles SQLite 3.54 through `rusqlite` 0.41, which closes RUSTSEC-2026-0459 (uninitialised memory returned for a mismatched database/WAL pair).

## [0.3.0] - 2026-11-09

### Breaking

- **CLI:** `cargo xtask new` is gone; `origin new` replaces it. `origin_xtask::new` and `NewOptions` moved to `origin-kit`.
- **MCP:** `bind()` requires a `Token`; the unauthenticated mode is gone.

### Added

- **CLI:** `origin new` creates a project without a checkout of Origin: `cargo install origin-kit`, then `origin new my-app`. The template is compiled into the binary. Details: [Installation](https://casoon.github.io/origin/docs/getting-started/installation/).
- **Platform:** `ProcessAllowlist::deny_arguments` and `within_roots` restrict what an allowed
  program may be asked to do; `check_invocation` is the gate every runner calls. Details:
  [Platform contracts](https://casoon.github.io/origin/docs/concepts/architecture/#platform-contracts).

### Changed

- **Pages:** the project site uses the current shared theme (0.12.6).
- **Site:** the footer follows the page language instead of always showing German text, and the
  start page now carries a release teaser and an FAQ (theme 0.11.1).
- **MCP:** `initialize` opens a session of its own (`Mcp-Session-Id`, Streamable HTTP), so
  several clients can attach to one GUI run and a reconnect works; the stdio proxy carries the
  session through. Details:
  [HTTP loopback & running instance attach](https://casoon.github.io/origin/docs/guides/ai-integration/#http-loopback--running-instance-attach).
- **Platform:** `StdProcessRunner` caps a program's output at 4 MiB while reading it instead of
  after buffering all of it, and stops the program after 10 minutes (`with_timeout` to change it).
- **Docs:** ADR-0031 and the AI integration guide describe the discovery file as implemented,
  instead of a GUI token negotiation and a product id that never existed.
- **Contributors:** the MCP confirmer tests check `isError` and that the tool stays uncalled, and
  `RelPath`'s doc no longer claims `.` components are rejected.

### Fixed

- **Auth:** a local request with a wrong or unreadable state is answered with 400 and ignored
  instead of ending the whole sign-in with an error.
- **Jobs:** a cancelled job that returns an error ends as `Cancelled`, not `Failed`.
- **Sync:** the retry jitter is derived from the engine seed, the target, its last attempt and the
  failure streak instead of being re-rolled on every scheduler tick, which let the earliest roll
  win and pulled retries to the lower bound of the window.
- **Sync:** a run is instrumented with its span instead of holding the span across `.await`, where
  it tagged the log lines of other syncs running meanwhile.

### Security

- **Auth:** each connection gets 10 s to send its request line, so a silent socket cannot hold up
  the browser's redirect until the flow times out.
- **MCP:** requests with a foreign `Host` or `Origin` are refused with 403, which keeps web pages
  and DNS rebinding out; the discovery file holding the token is created `0600` on Unix; and a
  request must arrive completely within 10 s.
- **Platform:** allowing a program no longer allows everything its arguments can do
  (`git -c core.sshCommand=…` ran any command), and a working directory must lie under a
  configured root — re-checked after symlinks are resolved.

## [0.2.1] - 2026-09-19

### Added

- **Client:** `eventChannel<Events>()` binds an event map once and returns a subscribe
  function whose handler payload narrows to the named event; `onEvent` stays for callers
  without a map. Details:
  [The frontend boundary](https://casoon.github.io/origin/docs/concepts/architecture/#the-frontend-boundary).
- **Docs:** project page with the HTML documentation at
  [casoon.github.io/origin](https://casoon.github.io/origin/).

### Fixed

- **Platform:** `origin-workspace-watch` reports macOS event paths relative to the
  workspace root (FSEvents reports `/private/var` for `/var`) and ignores events for the
  root itself.
- **Platform:** the shared workspace and process contract suites use platform-absolute
  roots, so they pass on Windows.

### Security

- **Dependencies:** the workspace lockfile moves `rustls` to 0.23.45 (RUSTSEC-2026-0285).

## [0.2.0] - 2026-09-11

### Added

- **Publishing:** all 29 crates are on crates.io, including the eight optional ones; the MCP
  core is published as `origin-mcp-core`. Details:
  [Publishing](https://casoon.github.io/origin/docs/lifecycle/publishing/#why-these-29-in-this-order).
- **npm:** the frontend packages are published as `@casoon/origin-client` and
  `@casoon/origin-ui`.
- **Platform:** contracts for workspace access, workspace watching, process execution,
  global shortcuts, user confirmation and the tray, each with an in-memory implementation
  and a shared contract test suite. Details:
  [Platform contracts](https://casoon.github.io/origin/docs/concepts/architecture/#platform-contracts).
- **Adapters:** `origin-workspace-fs`, `origin-workspace-watch` and `origin-process-std`
  implement the new workspace and process contracts.
- **MCP:** `origin-mcp-http` serves MCP over authenticated loopback HTTP and lets the stdio
  entry point proxy to a running instance. Details:
  [HTTP loopback](https://casoon.github.io/origin/docs/guides/ai-integration/#http-loopback--running-instance-attach).
- **Auth:** `AccountService::connect_with_token` connects accounts with a static token or
  personal access token. Details:
  [Static tokens and PATs](https://casoon.github.io/origin/docs/guides/authentication/#static-tokens-and-pats).
- **Manifest:** security profiles and a process execution allowlist. Details:
  [Security profiles](https://casoon.github.io/origin/docs/concepts/manifest/#security-profiles).

### Changed

- **MCP:** commit and delete tools need an explicit grant and a human confirmation; a
  missing or failed confirmation denies the call. Details:
  [Permissions](https://casoon.github.io/origin/docs/guides/ai-integration/#permissions).

## [0.1.0] - 2026-09-06

### Added

- **Platform:** first release of the 21 crates the application template depends on: error
  model, typed event bus, settings, storage, secrets, HTTP, telemetry, connector contract,
  composition root and the Tauri host. Details:
  [Crates](https://casoon.github.io/origin/docs/reference/crates/).
- **Auth:** OAuth with PKCE (https endpoints only) and account management with credential
  rollback. Details:
  [Authentication](https://casoon.github.io/origin/docs/guides/authentication/).
- **Sync:** sync engine with per-target single-flight runs, throttling and health. Details:
  [Sync and jobs](https://casoon.github.io/origin/docs/guides/sync-and-jobs/).
- **Jobs:** background jobs with progress and cancellation, plus `spawn_exclusive` and
  `spawn_awaitable` for one-at-a-time work and typed results. Details:
  [Jobs](https://casoon.github.io/origin/docs/guides/sync-and-jobs/#jobs).
- **MCP:** MCP server over stdio with an enforced initialize handshake and a read/propose
  permission level. Details:
  [AI integration](https://casoon.github.io/origin/docs/guides/ai-integration/).
- **xtask:** `cargo xtask` scaffolds products, generates capabilities from the app manifest
  and validates the architecture rules. Details:
  [App manifest](https://casoon.github.io/origin/docs/concepts/manifest/).

[Unreleased]: https://github.com/casoon/origin/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/casoon/origin/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/casoon/origin/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/casoon/origin/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/casoon/origin/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/casoon/origin/tree/v0.2.0
[0.1.0]: https://crates.io/crates/origin-app/0.1.0
