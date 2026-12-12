# ADR-0037  License validity: end date, version cap, major versions

Status:   Accepted
Date:     2026-12-11

## Context

ADR-0035 gave a license an end of use (`expires_on`) and a last release date for updates
(`updates_until`). Products also sell by version: a license for version 1 keeps working on
1.x and does not cover 2.0; the upgrade comes later, on the same key. Licensing must not
depend on any one product, and a product must not depend on licensing for its upgrade path.

## Decision

- **What a license allows is data on the server, not a new key.** The key stays; the
  document a workstation holds is replaced at the next refresh. An upgrade is a change on
  the server (`max_version`, `expires_on`, `features`), not a visit to every computer.
- **`max_version`** in the document is the highest application version the license covers:
  `"1"` is every 1.x.y, `"1.4"` up to 1.4.x. Absent: every version. The cap has no lower
  bound — a license for version 2 also covers version 1, and nothing forces an update.
- **A license that does not cover the running version** is not an error and not a lock: the
  workstation behaves as if it had no license — the trial if the installation still has one,
  otherwise restricted — and `LicenseStatus.problem` says which version the license covers
  (`LicenseTexts::version_not_covered`). A version that is not numeric (a development build)
  is always covered.
- **The end is announced.** `LicenseStatus.expires_in_days` counts the days to `expires_on`;
  `LicensePanel` warns from 30 days on. After the end the product is restricted, as without
  a license.
- **`updates_until`** stays what it was: information for the product's updater (releases
  dated later are not offered). The crate does not enforce it.
- **A product's major versions** are the product's to separate. Recommended, not required:
  a new major version uses its own data store and starts with demo data, the old version
  keeps running untouched, and moving the data is an explicit import or migration the user
  starts; the updater offers an old license's holders only releases it covers.
  `origin-license` takes no part in that.
- Compatibility: `max_version` is optional in protocol version 1; older clients ignore it.

## Consequences

- Annual, perpetual-with-updates and per-version models are all configuration on the server.
- `LicenseTexts` and `LicenseStatus` gained fields; products that build either by hand
  must add them.
- A version test license is a normal license with a short `expires_on` for that version.
