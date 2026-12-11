# ADR-0035  Licensing

Status:   Accepted
Date:     2026-12-11

## Context

Several products built on Origin are sold: they run fully once licensed and in a reduced
form otherwise. Avilo built this first (key entry in the settings, activation at a license
server, a signed document checked offline, seats and overbooking, a trial). The next
products need the same mechanism, and it should not be copied into each of them. The
license server (`licenses.casoon.de`) speaks a small, fixed protocol that every product
uses with its own tool id.

ADR-0009 asks for the third occurrence before promoting a feature. Licensing is the
exception: the protocol and the document format are already shared by design (one
server, one signing key), so a second copy in a second product would only drift.

## Decision

`origin-license` owns licensing.

- **What a product hardcodes** is a `LicenseConfig`: tool id, the server's Ed25519 public
  key, the trial (days, or none), the check interval, the texts. The server address
  defaults to `https://licenses.casoon.de` and can be changed.
- **The server is a port** (`LicenseServer`). `HttpLicenseServer` implements protocol
  version 1: `POST /v1/{activate,refresh,deactivate,release}` with
  `{tool, key, device_id, device_name, app_version, workstation}`; a success answers
  `{document, workstations}`, a refusal `{error, message, workstations}` (4xx); no answer
  or 5xx changes nothing on the workstation. Moving the server means another address or
  another implementation, not a change to the products.
- **The key is the product's to keep** (`LicenseStore`): a file for single-user tools
  (`FileLicenseStore`), the shared database where several workstations share one license.
  The document, the workstation's id and its own records stay in the workstation's data
  directory.
- **The document** is `base64url(JSON).base64url(Ed25519 signature)`. It counts when the
  signature holds, it names the tool and this workstation, and `valid_until` (and
  `expires_on`) are not past. It is refreshed from `refresh_after` on; a refusal ends the
  license on that workstation. An optional `features` list limits what the license unlocks;
  without it the license unlocks everything.
- **What the product may do** is one of three `Access` values: `Licensed`, `Trial`,
  `Restricted`. What restricted means is the product's decision; it asks
  `ensure_full()` before the operations it reserves and `unlocks(feature)` /
  `ensure_feature()` for features.
- **Tampering** is made tedious, not impossible: the public key is compiled in, the document
  is bound to a random workstation id, the workstation remembers the latest time it has
  seen (a clock turned back by more than 36 hours suspends trial and license) and its own
  start of the trial (emptying the shared store does not start a new trial). Anyone
  willing to patch the binary gets around all of it; that is accepted — the price is meant
  to be lower than that effort.
- `@casoon/origin-ui` has a `LicensePanel` for the settings; the product passes its own
  commands (`LicenseApi`), since it decides who may enter a key.

## Consequences

- A product gets licensing with a config, a store and four or five commands.
- The protocol is now a contract: changes to the server stay compatible with version 1
  (new fields are optional) or come as `/v2`.
- A leaked signing key needs a new key and new releases of every product.
