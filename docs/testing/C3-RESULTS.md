# C3 verification results

Status: scoped C3 acceptance checks pass; full architecture parity remains incomplete and requires milestone review.

## Changes

- Added an Axum server crate and `rusteval serve` CLI command. It binds only loopback, serves embedded assets, uses exact Host/Origin checks, a single-use URL-fragment bootstrap token, HttpOnly SameSite session cookie, CSRF token, CSP/no-store/nosniff headers, and no CORS.
- Added fixture-only local run creation, bounded one-at-a-time scheduling, sanitized run history (memory capped at 100 runs by default, explicit `--database` for persistence), JSON/JUnit/HTML exports, and bounded SSE update events.
- Added a responsive editorial dashboard using the V2 palette, serif display type, thin rules and rust accent. It includes accessible navigation, actual run summaries, client-side filtering, and all three report exports.
- Fixed a 390px viewport overflow found during browser verification; final measured document width was 375px at a 390px viewport.

## Architecture

See [ADR-0006](../adr/0006-loopback-dashboard.md) for the deliberate C3 boundary. The app shares the real offline engine, report renderer, and sanitized C1 store. It does not use prototype simulation state.

## Tests and actual results

- `cargo fmt --all --check` — passed.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` — passed.
- `cargo test --workspace --offline --locked` — passed, 37 tests total across assertions (3), CLI integration (12), engine (5), providers (5), report (3), server (6), and storage (3).
- `cargo audit --deny warnings` — passed; 239 dependencies scanned against 1,641 cached advisories, no findings.
- Browser run against `rusteval serve --config examples/rusteval.yaml --port 4320` — fixture run completed, gate PASS 2/2; filter displayed the matching run; JSON, JUnit XML, and HTML downloads all completed; “Skip to content” keyboard action navigated to main; 390px viewport had no horizontal overflow (375px document scroll width).
- Separate persistent server QA using `--database /tmp/rusteval-c3-qa.sqlite` — SQLite showed 1 run, 2 attempts, schema version 1.
- Automated server tests cover pinned Host, exact Origin, single-use bootstrap, CSRF rejection, successful session→run→history→JUnit export, bounded SSE delivery, no CORS header, and non-loopback bind rejection.

## Manual QA checklist

- [x] Run suite offline; expect gate PASS.
- [x] Filter history and export JSON/JUnit/HTML in browser.
- [x] Verify CSRF/Host/Origin denials and loopback binding tests.
- [x] Check keyboard skip-link and mobile viewport at 390px.

## Limitations

- No project/suite CRUD, findings triage API, provider settings, cancel API, session expiry, or default durable storage yet.
- SSE is bounded but has no Last-Event-ID replay; it is best-effort notification only.
- The run action uses the suite selected at server startup; only fixture-only suites execute.
- Browser QA was performed through a live local server in the available browser; cross-browser matrix and visual regression baseline remain unverified.

## Next milestone

C3 is ready for milestone review against this scoped acceptance. Full architecture parity remains incomplete as listed above. D1 CI/package work must not be treated as release readiness until the remaining local-service security and feature gaps are resolved.
