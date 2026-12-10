---
title: Updating a project
description: "Scaffold a product with origin new and keep it current with tested migrations."
order: 1
---

Decisions: [ADR-0025](https://github.com/casoon/origin/blob/main/adr/0025-project-migrations.md),
[ADR-0026](https://github.com/casoon/origin/blob/main/adr/0026-downstream-verification.md),
[ADR-0033](https://github.com/casoon/origin/blob/main/adr/0033-semver-policy.md),
[ADR-0034](https://github.com/casoon/origin/blob/main/adr/0034-update-ownership-and-execution.md).

## Two kinds of change

```text
library code        →  cargo / pnpm dependency bump
project structure   →  cargo xtask update
```

The first is solved by package managers. The second is what makes the difference
between a maintainable base and a template that was copied once — and it is what
`update` is for.

## Running it

Updates are run explicitly by each product's maintainer through `cargo xtask update`,
not by an automated cross-repo bot (ADR-0034). Because `xtask` is its own workspace
member that depends only on `origin-xtask`, `cargo xtask update` still compiles and runs
even if a breaking Origin release temporarily causes compiler errors in the product crate.

Standard upgrade sequence (for example, moving a derivative from `0.2` to `0.3`):

```bash
# 1. Bump the `origin-*` crates in Cargo.toml (and `@casoon/origin-*` in package.json)
cargo xtask update --dry-run   # 2. inspect pending migrations without writing
cargo xtask update             # 3. run migrations, regenerate Origin-owned files, bump app.toml
# 4. work through any printed manual checklist items and compiler errors
cargo xtask ci                 # 5. verify formatting, clippy, tests, generated files, and rules
```

Each project records the version it tracks:

```toml
[origin]
version = "0.3.0"
```

`update` runs the migrations between that and the current version, in order, then
regenerates and writes the new version back. Comments and layout in `app.toml` survive
— it is a file a human wrote and will read again.

A project tracking a *newer* version than the running build is refused rather than
downgraded: upgrade the Origin dependency instead.

## What a migration will not do

- It never edits product-owned files (ADR-0022).
- It never guesses where a decision is needed.

Both cases become a checklist:

```text
origin 0.1.0 → 0.2.0
  capability files are generated from app.toml

  Manual steps required:
  → src-tauri/capabilities/default.json grants permissions no profile covers
    (fs:allow-write-text-file, dialog:allow-open). Choose a profile in app.toml, or
    declare `hand_written_capabilities = true` under [origin.overrides].
```

That is the common case for an application that predates Origin. Widening a security
profile to fit is exactly the decision a migration must not make on someone's behalf.

## Deliberate deviations

```toml
[origin.overrides]
hand_written_capabilities = true
```

A migration skips what is listed here and reports it as skipped, rather than
overwriting a decision someone made on purpose (§46).

## How migrations are tested

Against frozen fixture projects in `crates/origin-xtask/tests/fixtures/`, copied into a
scratch directory and migrated. The tests cover the parts that are easy to get wrong:

- a convertible capability is replaced by a generated one
- one that no profile covers is left untouched, with the question handed back
- running twice changes nothing the second time
- `--dry-run` writes nothing
- comments in `app.toml` survive
- a project from the future is refused

Without fixtures, migrations are code that runs exactly once — in someone else's
repository.

## Starting a new project

```bash
cargo install origin-kit
origin new my-app --name "My App" --id dev.example.myapp
```

The result is not a blank window: it is the architecture contract, logging, error
handling, settings, secrets, storage, a security profile, CI, and a module that is
already testable without a desktop session. Its `xtask` is three lines, so the rules
and the generator arrive with a version bump.

Scaffolding uses released registry versions by default. Pass `--local` from inside a
checkout of Origin to point the generated project at it instead. Origin's own CI always tests
that local form against `main` (ADR-0026).
