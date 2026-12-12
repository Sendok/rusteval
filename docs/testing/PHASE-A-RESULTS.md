# Phase A verification record

2026-12-12 · Rust 1.93.0 · macOS 14.8.7 arm64

A1–A3 passed local acceptance and are ready for milestone review.

## Implementation

- **A1** · Five-crate Cargo workspace, domain models, bounded YAML parsing, Draft 2020-12 configuration validation, semantic preflight and canonical SHA-256 fingerprints.
- **A2** · Offline fixture replay, all six deterministic metrics, stable case/target/repetition ordering, status precedence, finding evidence and fail-closed aggregation.
- **A3** · Init, validate, run and report commands, separate diagnostic and JSON streams, atomic local artifacts and a versioned result schema.

See the [plan and audit](PHASE-A-PLAN.md) and [ADR](../adr/0001-phase-a-offline-foundation.md).

## Automated checks

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` | Exit 0 |
| `cargo build --release --offline --locked -p rusteval-cli` | Exit 0. Built the optimized CLI. |
| `cargo test --workspace --offline --locked` | Exit 0. 5 unit tests and 8 CLI integration tests passed. The same suite passed inside the macOS network-denial sandbox. |

The first acceptance-test run was red because the binary was still a stub. The completed run covers schema and invalid-config parity, stable fingerprints, attempt identity, unsupported live and semantic execution, all six assertion types, required FAIL/ERROR/SKIP precedence, exact threshold handling, critical findings, invalid artifact input, exit codes and payload exclusion.

## Network-denied release runs

Each invocation used `sandbox-exec -p '(version 1) (allow default) (deny network*)' target/release/rusteval`. A local loopback connect probe under the same policy returned EPERM. The passing and failing runs used `run --config <fixture> --json --output-dir <temporary-directory>`. The disk artifact and stdout matched byte for byte. Reopening each with `report --json` returned the same parsed result and gate exit.

| Scenario | Exit | Observed |
|---|---:|---|
| Passing fixture | 0 | PASS, 2/2 attempts passed, full coverage. [JSON artifact](artifacts/passing-run.json) |
| Failing fixture | 1 | FAIL, 1/2 attempts passed, full coverage. PASS_RATE and CRITICAL_FINDING both blocked the gate. [JSON artifact](artifacts/failing-run.json) |
| Invalid config | 2 | Diagnostic on stderr. Empty stdout. |
| Destination is an existing file | 3 | Diagnostic on stderr. Empty stdout. Existing file preserved. |

[Captured exit and sandbox evidence](artifacts/network-denied.json)

## Manual QA checklist

- [x] Create the example with `rusteval init`, validate it, and retry init. Existing config is preserved.
- [x] Inspect generated JSON schema v1 and compare the disk artifact with stdout. Inspect passing and blocking reports again with `rusteval report`.
- [x] Check invalid inputs and a failed report write. Errors go to stderr and JSON stdout stays empty.
- [x] Inspect blocked-run reasons, findings and result coverage. Look for the synthetic marker, fixture prompt and expected value in generated artifacts.

## Security evidence

The config parser rejects YAML anchors, aliases, explicit tags, multiple documents, duplicate keys, non-string mapping keys, excessive nesting and files larger than 1 MiB. Planning caps a suite at 10,000 attempts and 50,000 planned assertions. Deterministic checks bound regex and inline-schema compilation and refuse external schema retrieval. Artifact tests confirm static evidence and no prompt, fixture text or credential contents. Identifiers and fingerprints remain report metadata.

The locked workspace has 136 third-party packages including platform-specific resolutions. `cargo tree --locked --offline -e features` excludes reqwest, hyper, tokio, rustls and schema file/HTTP resolution. `cargo metadata --locked --offline --format-version 1` lists license expressions for every third-party package, including MIT, Apache-2.0, Unicode-3.0, BSD-2-Clause and Zlib options. This is an inventory check. Distribution license decisions and notices remain for release review.

`cargo audit --db <local-advisory-db> --no-fetch --deny warnings --json` (cargo-audit 0.23.0) exited 0. RustSec snapshot `9af89d8dc6de67777f9d58b78106c8add835ea2b` contained 1,641 advisories. The workspace had zero matching vulnerabilities and zero warnings, with no advisory IDs ignored. [Audit output](artifacts/cargo-audit.json)

## Limitations and next milestone

Fixture execution is sequential and its recorded latency is synthetic zero. Inline schemas use Draft 2020-12 with a bounded, nonrecursive local JSON Pointer subset. RustEval checks the report schema and displays the recorded gate when inspecting a report. Use the live process exit from `run` as the CI release decision. This milestone tested macOS arm64. Cross-platform verification, benchmarks and dashboard accessibility coverage remain pending. Controlled cancellation, retries, budget enforcement for billed calls, semantic scoring, storage/alternate formats, production UI, and CI/release verification follow their work-package dependencies.

After Phase A review, B1 can add authorized HTTP and OpenAI-compatible adapters, with local mocks for transport error, redaction, timeout and redirect tests. B2 and B3 follow their dependencies.
