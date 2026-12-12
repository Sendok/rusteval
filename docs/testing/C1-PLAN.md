# C1 milestone plan

## Scope and acceptance

Implement the C1 package in `docs/03-REPOSITORY.md`: local SQLite migration and run persistence; JSON, JUnit XML, and standalone escaped HTML report rendering; and baseline comparison. Preserve result schema v1 and CLI exit behavior. Offline fixture tests only; no live provider calls.

Acceptance evidence: database migration and newer-schema refusal tests; valid fixture persistence; report format golden tests and HTML escaping; baseline cohort mismatch and delta tests; CLI report and compare; workspace fmt, Clippy, and locked offline tests.

## Implementation outline

1. Add isolated `rusteval-storage` and `rusteval-report` crates.
2. Use a versioned SQLite schema with normalized run/attempt/assertion rows and immutable JSON run summary.
3. Add opt-in `run --database` to avoid implicit persistence. Strip evidence excerpts before database persistence.
4. Render existing v1 artifacts and compare only matching suite/manifest cohorts, keyed by case, target, and repeat index.
5. Record actual commands and limitations after verification.

## Architecture decision

See [ADR-0005](../adr/0005-local-storage-reports-baseline.md). The architecture blueprint proposes SQLx. C1 uses `rusqlite` with bundled SQLite: the current CLI is synchronous, and this avoids introducing an async runtime solely for embedded local persistence. Revisit if a shared async app/server requires SQLx. This deviation does not alter the on-disk SQL contract.
