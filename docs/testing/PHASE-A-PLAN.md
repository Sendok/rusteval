# Phase A implementation and acceptance plan

RustEval is an AI Quality & Security Engine positioned as a local-first AI production quality gate. “Never ship untested AI.” remains the product tagline.

## Blueprint audit

Reviewed README, AGENTS, docs/01–09, the engine spec, configuration schema, YAML/result/CI examples and HTML prototype with its smoke test. The repository is a blueprint bundle without Git metadata or existing Rust code.

| Issue | Phase A decision |
|---|---|
| Initial release scope is wider than A1–A3 | Work package dependencies govern implementation. Validate known live/semantic config and refuse it at the offline execution boundary. |
| The illustrative run result lacks a formal schema and manifest | Add a Draft 2020-12 result schema. Preserve the sample shape and make policy/version manifest and required counters optional v1 additions. |
| A3 specifies report without CLI syntax or format | Provide local JSON report inspection. C1 owns SQLite, JUnit, HTML and baselines. |
| Gate FAIL and INCOMPLETE exist alongside result statuses | Completed assertion ERROR is gate FAIL, exit 1. Operational errors exit 3. |
| Rust toolchain was unpinned and absent locally | Pin Rust 1.93.0 and record the verified platform. |
| Prototype uses simulated runs and findings | Preserve editorial V2 design and V3 messaging as the C3 UI reference. |
| License, distribution, GTM, benchmarks and later pillars are proposals | Distribution remains pending. Retain six-pillar scope in the roadmap. |

## Acceptance

1. A1. Create the edition 2024 workspace and domain contracts. Verify strict bounded parsing, config schema parity, duplicate IDs, fixture and judge prerequisites, and fingerprint stability.
2. A2. Compile deterministic checks once. Verify case × target × repetition expansion, PASS/FAIL/ERROR/SKIP aggregation, optional critical findings, thresholds and coverage. Cover all six fixture metrics.
3. A3. Deliver init, validate, run and report. Verify exits 0/1/2/3, machine JSON stdout, schema parity, safe diagnostics and safe writes. Execute passing and failing CLI runs under OS network denial and preserve sanitized evidence.

Review actual formatting, lint, offline test and dependency check results before Phase B.
