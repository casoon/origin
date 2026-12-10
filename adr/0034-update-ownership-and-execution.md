# ADR-0034  Update Execution and Ownership

Status:   Accepted
Date:     2026-12-10

## Context

`cargo xtask update` runs forward-only migrations between the Origin version recorded in
`app.toml` and the current release, regenerates Origin-owned files, and prints a manual
checklist where a human decision is required (ADR-0025). After moving scaffolding into
the standalone `origin` binary (`origin-kit`, ADR-0032), two questions remained open:

1. **Who runs `update`:** an automated pull request per derivative on every Origin
   release, or an explicit manual step run by the derivative's maintainer?
2. **Where `update` lives:** inside `origin-xtask` (`cargo xtask update`), or moved into
   the standalone `origin` binary (`origin-kit`) next to `origin new`?

## Decision

### 1. Updates are run manually by each derivative

Upgrading a derivative is an explicit step run by its maintainer, not an automated bot
PR pushed across repositories.

- Origin currently serves a small set of products. A cross-repo bot adds token
  management, runner maintenance, and noisy PRs that still halt whenever a migration
  emits a manual checklist (such as security-profile decisions).
- Running `cargo xtask update` locally after bumping dependencies produces one clean,
  reviewable diff in the derivative's own branch and CI.

### 2. `update` stays in `origin-xtask`

`update` remains in `origin-xtask` (`cargo xtask update`) rather than moving into
`origin-kit`.

- **Lockstep by construction:** The derivative's `xtask` depends on the exact
  `origin-xtask` version declared in its `Cargo.toml`. `validate`, `generate`, and
  `update` therefore always agree on `CURRENT_VERSION` and the active rules — there is
  no version skew against a globally installed `origin` binary.
- **Compiles independently of the product crate:** A derivative's `xtask` is its own
  workspace member that depends only on `origin-xtask`, never on `src-tauri` or product
  domain crates. Even when a breaking Origin release causes compile errors in product
  code, `cargo xtask update` (i.e. `cargo run -p xtask -- update`) still compiles and
  runs cleanly before the product code is adapted.

## Consequences

- `origin-kit` stays focused on scaffolding (`origin new` and future scaffold profiles);
  `origin-xtask` owns the full in-project lifecycle (`validate`, `generate`, `update`,
  `ci`).
- No cross-repository automation infrastructure is needed to release Origin.
- The upgrade procedure is one documented sequence in `docs/lifecycle/updating.md`:
  bump Origin dependencies → `cargo xtask update --dry-run` → `cargo xtask update` →
  apply any checklist items and compiler fixes → `cargo xtask ci`.
