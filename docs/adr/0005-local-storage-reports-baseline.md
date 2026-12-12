# ADR-0005: local C1 persistence and reports

Status: accepted for C1 implementation

## Context

C1 requires local SQLite migrations, JSON/JUnit/HTML reports, and baseline comparison. The current application surface is a synchronous CLI and engine. Run evidence can contain prompt/answer excerpts, and raw payload persistence is off by default.

## Decision

Use `rusqlite` with bundled SQLite in an isolated storage crate; apply schema migrations transactionally and reject databases with a newer `user_version`. Save runs only when the user passes `--database`. Store summaries and normalized attempt/assertion measurements, while clearing evidence excerpts from database copies. Keep the original explicit JSON run artifact contract unchanged. Put report presentation and baseline comparison in a separate crate. Escape all report text and write no scripts into HTML.

Baseline matching requires identical suite ID and manifest, and pairs attempt results by case ID, target ID, and repeat index. It reports added/removed attempts separately from status changes; it does not infer causal quality improvements or compare unlike cohorts.

## Consequences

Synchronous local persistence avoids an unnecessary async runtime and bundling SQLite enables offline builds. This differs from the architecture's proposed SQLx choice; revisit before adding an async service. Persistence is opt-in, and stored evidence excerpts are removed, but metadata such as IDs, timing, statuses, and configuration hash remains. JSON exports retain the v1 evidence supplied by the run. HTML is static and has no interactive scripts.
