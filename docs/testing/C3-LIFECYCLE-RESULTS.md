# C3 lifecycle hardening results

Status: implemented and locally verified; cross-platform hosted validation pending.

## Changes

- Sessions now expire after eight hours; cookie and server-side expiry match. Expired API requests clear the session ID/CSRF state and return unauthorized.
- Added CSRF-protected `POST /api/v1/runs/cancel`, wired it to the engine's cooperative cancellation flag, and verified an active synthetic fixture run ends INCOMPLETE.
- Run events now carry process-local monotonic SSE IDs, use a 128-entry replay ring, honor `Last-Event-ID`, and emit `stream.reset` when requested history was evicted.
- SSE streams terminate at session expiry. At most eight concurrent event streams are accepted; closed clients release their slot.
- Added an accessible dashboard cancel button visible during an active run and a clear interrupted-run message.
- Added [ADR-0009](../adr/0009-dashboard-session-and-event-lifecycle.md).

## Tests and actual results

- Test-first record: initial focused server tests failed to compile because expiry/cancellation/event-history APIs did not yet exist.
- `cargo +1.93.0 fmt --all -- --check` — passed.
- `cargo +1.93.0 test -p rusteval-server --offline --locked` — passed, 13 tests, including expiry, cancellation API/engine integration, CSRF denial, replay/reset, bounded client slots, disconnect cleanup, and SSE expiry.
- `cargo +1.93.0 clippy --workspace --all-targets --offline --locked -- -D warnings` — passed.
- `cargo +1.93.0 test --workspace --offline --locked` — passed, 44 tests across the workspace (16 test binaries/doc-test suites also reported success).
- `python3 -m unittest discover -s tests/research -v` — passed, 13 tests.
- `cargo +1.93.0 audit --deny warnings --json` — passed; JSON evidence is saved as [`cargo-audit-c3-lifecycle.json`](artifacts/cargo-audit-c3-lifecycle.json).
- `actionlint .github/workflows/ci.yml`, Ruby YAML parse, `node --check apps/dashboard/app.js`, and `git diff --check` — passed.
- Local browser QA: dashboard loaded the synthetic `dashboard-cancel-qa` fixture, completed 10,000/10,000 attempts with gate PASS, and rendered run history plus JSON/JUnit/HTML export controls. The run completed before the cancel control could be clicked, so browser interaction with cancellation and responsive/mobile layout remain unverified; cancellation itself is covered by the active-run server integration test.

## Manual QA checklist

- [x] Exercise active-run cancellation and verify the run gate is INCOMPLETE through the server integration test.
- [x] Verify invalid/stale SSE IDs, reset behavior, expiry and client-slot release with server tests.
- [x] Open dashboard in browser and verify fixture run, gate status, run history and report export controls.
- [ ] Click cancel during a live dashboard run; browser run completed before interaction.
- [ ] Check status announcement and responsive/mobile layout.
- [ ] Run full workspace CI and hosted Linux/macOS/Windows matrix after review.

## Remaining C3 backlog

Project/suite CRUD, findings triage, provider settings, and default durable history remain unimplemented. They are outside this lifecycle slice. Cross-browser/manual accessibility review remains pending. Cancellation is cooperative and never guarantees cancellation of external provider billing; current dashboard runs are fixture-only.

## Next step

Review this lifecycle slice and complete hosted CI; then plan the remaining C3 workspace/history features separately. D2 acceptance also remains open as recorded in [D2 results](D2-RESULTS.md); do not advance to E1 until all active gates are accepted.
