# ADR-0033  Semver Policy for the Platform Crates

Status:   Accepted
Date:     2026-12-10

## Context

All `origin-*` crates on crates.io and both npm packages (`@casoon/origin-client`,
`@casoon/origin-ui`) share one workspace version and are released together. While Origin
is `0.x`, the changelog states that a minor version may change the public API, but
nothing defined what actually counts as a breaking change for crates whose primary public
surface consists of traits implemented by products, adapters, and test doubles.

## Decision

### 1. Lockstep versioning

All published `origin-*` crates and both npm packages share one version. Products upgrade
Origin as a single coherent set rather than mixing incompatible crate minors.

### 2. What counts as breaking for a contract crate

In addition to standard Rust SemVer breaks (removing or renaming public items, changing
signatures, removing enum variants or struct fields), the following are breaking changes:

- **Adding a required method to a public trait.** Every downstream adapter and test double
  fails to compile.
- **Tightening a shared contract test suite** so that previously conforming adapters fail.
- **Weakening a fail-closed default** or changing a security profile's meaning in a way
  that widens permissions silently.

### 3. Default trait methods and security boundaries

Adding a new method to an existing trait with a default implementation is non-breaking
**only** when the default preserves every safety and security invariant (for example,
returning `Err(AppError::unsupported(...))` or failing closed with
`ConfirmationDecision::Denied`).

Where a silent default would weaken a security property — such as bypassing an allowlist
check or approving a mutating action — a default implementation is forbidden. The method
must be required and shipped in a breaking release.

### 4. Extensibility primitives

- **Contract traits** (`Storage`, `SecretStore`, `HttpClient`, `ConfirmationService`,
  `ProcessRunner`, `WorkspaceFs`, …) stay **unsealed** so products and tests can
  implement them freely. Behavioural compatibility is enforced by the shared `testing`
  contract suites rather than by sealing.
- **Public data enums and error/event types** expected to grow use `#[non_exhaustive]`
  where downstream exhaustive matching would turn every addition into a breaking change.

### 5. Pre-1.0 vs. 1.0+

- **While `0.x`:** Breaking changes land in minor releases (`0.3` → `0.4`). Patch
  releases (`0.4.0` → `0.4.1`) are strictly bug fixes, security fixes, and additive,
  backwards-compatible changes. Raising the minimum supported Rust version (`MSRV`) lands
  in a minor release unless an upstream security fix forces it in a patch release.
- **From `1.0` onward:** Breaking changes require a major bump (`1.x` → `2.0`). Minor
  releases are additive only (including MSRV bumps, documented in the changelog).

### 6. Relationship to `cargo xtask update` (ADR-0025)

- **Rust/TypeScript API breaks** are surfaced by the compiler and documented under
  `### Breaking` in `CHANGELOG.md`.
- **Structural or configuration breaks** (`app.toml` schema, generated capability layout,
  template conventions) must ship with a forward-only, fixture-tested migration in
  `origin-xtask` (ADR-0025), or explicitly document why none is needed.

## Consequences

- Downstream products can take patch updates without code changes and know exactly what
  to review on a minor bump.
- Contributors have a clear rule for deciding between a default trait method and a
  breaking minor release.
- Security invariants can never be quietly eroded to avoid a version bump.
