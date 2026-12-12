# ADR-0006: first local dashboard service boundary

Status: accepted for C3 implementation

## Context

The blueprint calls for a local API and dashboard with a loopback listener, single-use bootstrap token, same-origin session, CSRF defense, and no arbitrary file/shell access. Existing CLI orchestration is not yet factored into a reusable app crate and projects/suites are not persisted as entities.

## Decision

Ship a narrow Axum service launched by `rusteval serve`. Bind only to a loopback IP, pin the exact Host and Origin, pass a random one-time bootstrap token in the URL fragment, exchange it for an HttpOnly SameSite=Strict session cookie and CSRF token, and do not enable CORS. Serve embedded dashboard assets with CSP and no-store/nosniff headers. API run creation only loads the suite chosen at server startup and accepts fixture-only plans. Run summaries remain in memory unless the operator supplies an explicit SQLite `--database`; memory history is capped at 100 runs, and persistence reuses C1's sanitized store. Bound execution to one active run and publish events on a 128-entry broadcast channel.

This version does not add project/suite CRUD, arbitrary path access, provider configuration, API-driven cancellation, Last-Event-ID replay, or a shared application-services crate. The dashboard labels the active environment local and notes fixture-only execution.

## Consequences

The prototype's simulated actions are not used as production state. API routes share the real offline engine and C1 report/storage code. The narrow boundary avoids silently treating an untrusted API path as filesystem authority. Session state and in-memory history end when the process exits; opt-in SQLite is required for durable run history. SSE drops events for lagged clients and does not replay on reconnect, which must be addressed before claiming full architecture parity.
