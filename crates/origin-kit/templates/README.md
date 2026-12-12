# __PRODUCT_NAME__

A desktop application built on [Origin](https://github.com/casoon/origin) — Rust, Tauri
and Svelte.

## What you already have

This is not an empty window. The scaffold ships with:

| | |
| --- | --- |
| **Architecture** | domain logic in Rust, testable without starting Tauri |
| **Errors** | one normalised model; the frontend switches on a kind, never on a message |
| **Storage** | SQLite for cache, read models and settings |
| **Secrets** | the OS keychain — never the database |
| **Settings** | typed, with key and default declared together |
| **Logging** | structured tracing with correlation fields |
| **Security** | a named capability profile per window; no blanket filesystem or shell access |
| **CI** | architecture rules, generated-file checks, tests on three platforms |
| **Release** | a tag-driven workflow that builds for macOS, Windows and Linux |

## Requirements

| Tool | Version |
| --- | --- |
| Rust | 1.89 or newer |
| Node | 22 or newer |
| pnpm | 10 or newer |
| Tauri CLI | 2.x — `cargo install tauri-cli --version "^2"` |

On Linux, also install `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
`libayatana-appindicator3-dev`, `librsvg2-dev` and `libsoup-3.0-dev`.

## Running it

```bash
pnpm install
cargo tauri dev
```

## Layout

```text
app.toml            what this product is — generated config comes from here
src-tauri/          the Rust application
  src/lib.rs          the composition root: every dependency in one function
  src/example.rs      a feature area; replace it with your own
# origin-kit: if license
  src/license.rs      the license: tool id, public key, wiring
# origin-kit: end
  src/commands.rs     the IPC surface
  capabilities/       generated — do not edit
ui/                 the Svelte frontend
  src/client.ts       typed wrappers around commands
# origin-kit: if license
  src/Settings.svelte the settings view with the license panel
# origin-kit: end
xtask/              three lines; the tasks live in origin-xtask
docs/               how to work on this project
```

## Everyday commands

```bash
cargo tauri dev              # run the app
cargo test --workspace       # Rust tests — no desktop session required
pnpm check                   # TypeScript and Svelte checks

cargo xtask validate         # enforce the architecture rules
cargo xtask generate         # write the files derived from app.toml
cargo xtask generate --check # fail if generated files are stale or hand-edited
cargo xtask update           # adopt a newer Origin version
cargo xtask ci               # everything CI runs
```

## Where to go next

Only [ARCHITECTURE.md](ARCHITECTURE.md) and what `cargo xtask validate` checks are
binding — everything else is reference and can wait until you need it. Recommended
reading order:

1. [ARCHITECTURE.md](ARCHITECTURE.md) — the binding rules (~70 lines)
2. [docs/getting-started.md](docs/getting-started.md) — the tour of this layout
3. [docs/adding-a-feature.md](docs/adding-a-feature.md) — module, command, client, test
4. [docs/security.md](docs/security.md) — capabilities, secrets, what not to grant

Read later when needed: [docs/updating-origin.md](docs/updating-origin.md) (staying
current), [docs/releasing.md](docs/releasing.md) (signing and notarisation), and the
[Origin ADRs](https://github.com/casoon/origin/tree/main/adr) when you want the reason
behind a rule.

If you expose MCP tools, review every tool description like public API — see the
[AI integration guide](https://casoon.github.io/origin/docs/guides/ai-integration/#reviewing-tool-descriptions).

<!-- origin-kit: if license -->
## Licensing

This application is licensable through `origin-license` (tool id `__LICENSE_TOOL__`).

- **Public key.** Replace `PUBLIC_KEY` in `src-tauri/src/license.rs` with the public key
  of your license server (32 bytes, base64url). Until you do, the application stops at
  startup with a message saying so.
- **Restricted mode.** Without a valid license the application is restricted, and what
  that means is decided where the code asks: `ensure_full()?` before an operation the
  restricted mode does not allow, `unlocks("feature")` for a feature the license may or
  may not include. Both are methods of the `LicenseService`, which any module gets with
  `require::<LicenseService>()`. For a trial, add `.with_trial_days(30)` to the
  `LicenseConfig`.
- **Settings.** The key is entered in `ui/src/Settings.svelte` (`LicensePanel`); the
  `license_*` commands in `src-tauri/src/commands.rs` serve it, and the key is kept in
  `license.json` in the data directory.

See the [licensing guide](https://casoon.github.io/origin/docs/guides/licensing/) for
the details.

<!-- origin-kit: end -->
## Before you ship

- Replace the placeholder icons in `src-tauri/icons` (`cargo tauri icon your-icon.png`).
- Delete the example module once you have a real feature.
- Read [docs/releasing.md](docs/releasing.md) — until you configure signing, builds are
  unsigned, which is fine for development and not fine for users.
