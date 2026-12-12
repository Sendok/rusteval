# Changelog

## Unreleased · D2 research tooling

- Added an offline fixture benchmark runner with a generated bounded workload, machine metadata, raw timings, percentiles, peak child RSS, and explicit reference-machine comparability.
- Added an aggregate-only judge scorecard for anonymized human labels and predictions; it reports coverage, confusion matrix, agreement, uncertainty, and per-rubric metrics without retaining item IDs or payloads.
- Added a consent-first partner pilot kit. No partner was contacted, no pilot was performed, and no live judge API was called.
- Added standard-library Python research-tool tests to the cross-platform CI matrix.
- Hosted D2 validation passed on Ubuntu, macOS and Windows, with audit/SBOM and network-denied fixtures. Human-adjudicated judge evidence and owner-authorized pilot feedback remain pending.

## 0.1.0 · Phase A

- Added a local CLI with suite initialization, config validation, offline fixture evaluation and JSON report inspection.
- Added deterministic exact, contains, forbidden text, regex, JSON Schema and latency assertions.
- Added release gates with stable exit codes, synthetic findings and a versioned JSON result contract.
- Added passing and blocking fixture suites. See the [verification record](docs/testing/PHASE-A-RESULTS.md) for test and audit evidence.

B1 validation: formatting and warning-free Clippy passed; 17 workspace tests passed; the pinned local RustSec database found no matching advisories or warnings.

## B2 · Structured semantic judge

- Added relevance, policy compliance, and context-groundedness checks through an explicitly approved compatible judge endpoint.
- Added strict score, decision, source, and exact-quote evidence validation. Invalid or ambiguous judge results fail closed.
- Added local mock coverage for judge protocol and separate origin approval.
- Judge usage remains unknown in generated reports.

## B3 · Bounded execution

- Added deterministic bounded worker scheduling with ordered result collection.
- Added strict worst-case budget preflight for live targets and judges.
- Added opt-in idempotent target transport retries within the reserved ceiling.
- Added Ctrl+C cancellation with skipped pending attempts, incomplete gate, and exit 3.
- Added scheduler, budget, cancellation, and local retry tests. See the B3 verification record.
