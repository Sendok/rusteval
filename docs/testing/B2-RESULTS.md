# B2 verification record

## Implemented

B2 adds a compatible chat-completions judge for relevance, policy compliance, and groundedness against supplied context. Judge calls use a separate allowlisted origin, loopback/private consent, bounded output, timeout, disabled redirects, and sanitized typed errors. Result v1 records the judge run mode, assertion score, static reason, and only source-linked quotes verified against supplied input, output, or context. Unknown judge token and cost usage remain null.

## Acceptance evidence

- Structured responses reject invalid score ranges, inconsistent decisions, extra properties, unrecognized sources, non-verbatim evidence, and malformed output.
- Ambiguous policy decisions map to ERROR. Policy decisions require score 0 or 1. Relevance/groundedness decisions must match their configured thresholds.
- Grounding requires supplied context and at least one supported evidence quote. This measures support relative to that context, not absolute truth.
- CLI integration approves the judge separately, calls a local mock, and validates the resulting report against result v1.
- Existing HTTP and fixture tests still pass.

No external judge or AI service was called.

## Commands and actual results

- `cargo fmt --all --check` · passed.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` · passed.
- `cargo test --workspace --offline --locked` · passed, 3 assertion unit tests, 10 CLI integration tests, 2 engine unit tests and 5 provider tests.
- `cargo audit --db <local-advisory-db> --no-fetch --deny warnings --json` · passed against local advisory snapshot with no matching issues or warnings. [Audit output](artifacts/cargo-audit-b2.json)

The judge prompt sends case input, target output, supplied context and rubric text to the configured judge endpoint. The returned exact evidence quote is stored after source verification, up to 512 bytes per quote. Keep those source fields synthetic or approved for that endpoint. No external endpoint was called during verification.

B2 is complete for the local contract. See the [B2 plan](B2-PLAN.md) and [ADR](../adr/0003-bounded-semantic-judge.md). The next dependent package is B3 scheduler, budget, repeat and cancellation support.
