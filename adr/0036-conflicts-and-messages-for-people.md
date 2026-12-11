# ADR-0036  Conflicts and Messages for People

Status:   Accepted
Date:     2026-12-11

## Context

`ErrorContract::message` carried `AppError`'s `Display`, e.g. `validation error: the name
must not be empty` — fine in a log, noise in a banner, and the category already travels as
`kind`. Products also need two things the error model could not say: that a record was
changed by someone else in the meantime (optimistic locking), and *which* clashes made a
change fail, so a view can offer the matching way out without parsing text.

## Decision

- `ErrorContract::message` is `AppError::human_message()`: the caller's detail without the
  category prefix, first letter capitalised. `Display` (logs) is unchanged. Where the
  category matters to a machine reader — the MCP tool result — `Display` is used.
- `ErrorKind::Conflict` / `AppError::Conflict`: the data changed since the caller read it.
  Needs user action (reload), not retryable.
- `AppError::ValidationConflicts { message, conflicts }` is a validation error with a list
  of `ErrorConflict { kind, message }`; `ErrorContract::conflicts` carries it (empty
  otherwise). `kind` is a string the product defines; Origin does not interpret it.
  `OriginError.hasConflict(kind)` checks for one in the frontend.

## Consequences

- Error texts are written to follow the prefix in logs and to stand alone in the UI.
- Products keep their own conflict codes as constants.
