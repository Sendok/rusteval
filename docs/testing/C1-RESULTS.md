# C1 verification results

Status: implementation complete; C1 acceptance checks pass, pending milestone review.

## Changes

- Added `rusteval-storage` with transactional schema v1 migration, foreign keys, normalized runs/attempts/assertion results, duplicate prevention, and refusal of newer database schemas.
- Added optional `rusteval run --database <path>` local history persistence. Evidence excerpt arrays are removed from database copies; the explicit JSON artifact remains v1-compatible.
- Added `rusteval-report` JSON/JUnit/standalone HTML rendering and compatible-cohort status comparison.
- Added `rusteval report --format json|junit|html` and `rusteval compare <baseline> <current>`.
- Preserved the hidden legacy `report --json` alias for existing CLI integrations.

## Architecture

See [ADR-0005](../adr/0005-local-storage-reports-baseline.md) for the `rusqlite` deviation from proposed SQLx and comparison semantics.

## Tests and actual results

Commands run in the workspace with Rust 1.93 and a locked, offline dependency graph:

- `cargo fmt --all --check` — passed.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` — passed.
- `cargo test --workspace --offline --locked` — passed, 30 tests total across assertions (3), CLI integration (11), engine (5), providers (5), report (3), and storage (3); no failures.
- `cargo audit --deny warnings` — passed after upgrading rusqlite/libsqlite3-sys to a patched release; local advisory database loaded 1,641 advisories and scanned 229 dependencies with no finding.
- `target/debug/rusteval run --config examples/rusteval.yaml --database /tmp/rusteval-c1-qa.sqlite --output-dir /tmp/rusteval-c1-artifacts` — exit 0, fixture gate PASS, 2/2 attempts.
- `target/debug/rusteval report <fixture-artifact> --format junit` — exit 0; emitted one `<testsuite>` with two passing `<testcase>` entries.
- `target/debug/rusteval compare <artifact> <same-artifact>` — exit 0; added/removed/changed all 0 and both pass rates 1.0.
- `sqlite3 /tmp/rusteval-c1-qa.sqlite 'select count(*) from runs; select count(*) from attempts; select count(*) from assertion_results; pragma user_version;'` — output `1`, `2`, `2`, `1`.

The project-wide Rust test count above includes the C1 report golden JSON/JUnit/HTML tests, hostile HTML escaping, baseline change/cohort rejection, migration/newer-schema guard, and fixture database round-trip with evidence removal.

## Manual QA checklist

- [x] Run offline fixture with `--database` and inspect row counts and schema version with SQLite.
- [x] Render JUnit from a fixture artifact; JSON/JUnit/HTML golden tests pass, and HTML escaping is verified.
- [x] Compare a compatible cohort; unit test verifies an incompatible manifest is rejected.
- [ ] Confirm default run without `--database` creates no database (opt-in flag inspection only; filesystem absence not separately verified).

## Limitations

- Store currently exposes run lookup by ID and a count, not project/history queries or retention/purge.
- Storage is synchronous; no single-writer queue or WAL configuration yet.
- Baseline uses suite/manifest equality and attempt identity; it does not compare distribution confidence or metric score deltas.
- HTML is a basic static report rather than the dashboard's editorial report page.
- No XML parser or browser-based report test is included yet.

## Next milestone

C1 is ready for milestone review. C2 is next: authorized synthetic security checks and safety policy. Do not start C2 before C1 review.
