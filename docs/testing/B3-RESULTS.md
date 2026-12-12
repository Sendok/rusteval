# B3 verification record

## Implemented

Attempts expand in stable case, target, repetition order and run on at most the configured number of workers. The CLI installs a Ctrl+C handler. Cancellation prevents queued jobs from starting, marks those attempts SKIP, and records an INCOMPLETE run with gate reason INCOMPLETE and exit 3. In-flight synchronous calls continue until response or request timeout.

Strict budgeting computes a worst-case total with checked integer arithmetic before client construction or dispatch. Live target and judge entries need per-call caps. Idempotent HTTP targets may retry transport errors up to max_retries. Every possible retry is included in the preflight estimate. HTTP status and malformed response errors are terminal. Targets without idempotent=true do not retry.

## Acceptance

- [x] Bounded worker unit test checks maximum active work and stable task order.
- [x] Cancellation unit and engine tests verify undispatched attempts become SKIP and the gate becomes INCOMPLETE.
- [x] HTTP CLI test denies a run when estimated worst-case cost exceeds its configured budget, before contacting the server.
- [x] Local HTTP mock test drops the first connection and returns a valid response on the idempotent retry. The successful attempt remains one planned case attempt.
- [x] Phase A fixture, B1 HTTP and B2 judge tests pass with B3 changes.

## Actual checks

Rust 1.93.0 on macOS arm64.

- `cargo fmt --all --check` · passed.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` · passed.
- `cargo test --workspace --offline --locked` · passed, 3 assertion unit tests, 11 CLI integration tests, 5 engine unit tests and 5 provider tests.
- `cargo audit --db <local-advisory-db> --no-fetch --deny warnings --json` · passed with zero matching vulnerabilities or warnings. [Audit output](artifacts/cargo-audit-b3.json)

All network behavior in tests used disposable loopback mocks. No external service was contacted.

## Limits and next milestone

Budget ceilings are user-provided upper-bound estimates. Actual provider billing is not measured. Unknown token and cost usage remain null. HTTP calls are synchronous. Cancellation stops undispatched work and waits for active requests to finish or time out. Retry currently applies only to transport errors. Judge calls are not retried. Cross-platform tests, atomic in-flight cost reservations and persisted resume semantics remain outstanding.

B3 is ready for milestone review. C1 is next for SQLite persistence, report formats and baseline comparison.
