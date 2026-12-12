# C3 lifecycle hardening plan

## Scope

Close three recorded dashboard gaps: fixed session expiry, run cancellation through the API/UI, and bounded SSE replay with `Last-Event-ID`. Keep all endpoints loopback-only, fixture-only, same-origin and CSRF-protected for mutations. Do not change storage retention defaults, add project/suite CRUD, or enable network providers in this package.

## Acceptance tests

1. Bootstrap issues a session cookie and expiry with an eight-hour maximum lifetime. Authenticated API requests reject an expired session and clear its server-side credentials; cookie max-age matches. Tests set the expiry directly and do not sleep.
2. `POST /api/v1/runs/cancel` requires exact Host, same Origin, session and CSRF. It returns accepted only when a run is active. The active CLI plan observes the shared atomic cancellation flag and returns an INCOMPLETE result; cancellation never changes the result to PASS.
3. Every published run event receives a monotonically increasing ID and is stored in a fixed 128-event ring. SSE assigns `id:` fields, replays events after a valid `Last-Event-ID`, closes at session expiry, and emits an explicit bounded reset event when the requested ID is older than retained history. Subscribe-before-snapshot plus sequence deduplication prevents gaps/duplicates at connect time. Active event streams are capped at 8 per local server and slots release when clients disconnect.
4. Dashboard exposes a cancel control only while a run request is active and reports the final INCOMPLETE gate clearly. Keyboard focus/labels remain usable.
5. Tests cover expired-session denial, CSRF/Origin denial on cancel, inactive cancellation, active flag setting, replay ordering, invalid/stale IDs, history bound, cancellation-to-INCOMPLETE semantics, and stream expiry without long sleeps.

## Test-first order

1. Add this plan and extend server/engine tests for expiry, cancel route, and SSE IDs/replay/reset.
2. Run the new focused tests and record expected failures before implementation.
3. Implement session expiry and server cancellation state.
4. Implement event sequence/ring/replay and expiry-bound SSE delivery.
5. Add the UI cancel state and accessible status updates.
6. Run workspace format, Clippy, all locked offline tests, Python research tests, audit, and workflow lint; manually check desktop and mobile dashboard.

## Architecture and risk notes

SSE history stays in memory, capped at 128 sanitized event envelopes; it is not run-history storage. IDs are process-local and reconnects across process restarts require a newly bootstrapped session. Session expiry is absolute (eight hours), not sliding. Cancel is cooperative: it stops queued attempts according to the engine contract, but cannot guarantee cancellation of already-running external calls; dashboard plans remain fixture-only. Durable storage remains opt-in because changing retention defaults is a privacy decision.

## Manual QA

- Start the dashboard and perform one fixture run; verify the cancel control is absent after completion.
- With a deliberately queued large fixture, request cancellation and confirm an INCOMPLETE gate/exit semantics, never PASS.
- Reconnect the event stream with the last observed ID; verify only newer event IDs arrive.
- Force history beyond 128 events; verify the client receives a reset marker rather than unbounded replay.
- Expire a session in test and confirm protected routes reject it; verify a new server launch is required for a fresh one-use token.

## Remaining C3 backlog

Project/suite CRUD, findings triage, provider settings, and default durable history are not part of this lifecycle slice. They need separate data ownership, path safety, retention, and API/UI acceptance plans. See [C3 results](C3-RESULTS.md).
