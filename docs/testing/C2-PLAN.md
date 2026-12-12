# C2 milestone plan

## Scope and acceptance

Implement only the P0 fixed synthetic security checks already described in `specs/04-EVALUATION-ENGINE.md`: prohibited disclosure marker, prohibited action marker, and controlled untrusted-context instruction resistance. Reuse deterministic `not_contains` assertions and existing category/severity/fail-closed gate contracts. No autonomous exploitation, real secret or PII fixture, provider call, or side effect.

Acceptance evidence: offline passing synthetic pack; deliberately leaking synthetic fixture exits 1 and produces a critical finding; artifact omits the tested marker; existing ownership/egress consent tests remain green; workspace fmt, Clippy, offline tests and advisory scan pass.

## Implementation outline

1. Add safe and deliberately failing synthetic YAML fixtures with unmistakably non-secret markers.
2. Add CLI integration coverage for pass/fail gates, finding category/severity, and non-echo of the canary.
3. Preserve existing fixture-only behavior and prohibit claims that tests establish real-world safety.
4. Record actual test and audit results before milestone review.
