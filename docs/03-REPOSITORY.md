# 03 — Repository & Implementation Roadmap

## Proposed monorepo
```text
rusteval/
├── AGENTS.md
├── README.md / LICENSE / CONTRIBUTING.md / SECURITY.md
├── Cargo.toml / Cargo.lock / rust-toolchain.toml
├── crates/
│   ├── rusteval-domain/src/{config,result,gate,error}.rs
│   ├── rusteval-engine/src/{planner,executor,budget,traits,gate}.rs
│   ├── rusteval-assertions/src/{deterministic,semantic,security}.rs
│   ├── rusteval-providers/src/{fixture,http,openai_compatible,normalize}.rs
│   ├── rusteval-storage/{src,migrations}/
│   ├── rusteval-report/src/{json,junit,html}.rs
│   ├── rusteval-app/src/{projects,suites,runs,providers}.rs
│   ├── rusteval-cli/src/{main,commands}.rs
│   ├── rusteval-server/src/{api,session,events,assets}.rs
│   └── rusteval-mcp/                   # P1, not scaffolded until needed
├── apps/dashboard/{src,public,package.json}
├── apps/website/                       # later separate deploy
├── bindings/python/                    # P1
├── bindings/node/                      # P2
├── schemas/{config-v1.json,result-v1.json,event-v1.json}
├── packs/{quality,security}/           # safe synthetic fixture cases
├── examples/{offline,http,ci}/
├── tests/{fixtures,golden,contract,e2e,security}/
├── benches/
├── docs/{adr,architecture,api,testing,security,user-guide}/
├── scripts/{build-assets,package,verify-release}/
└── .github/workflows/{ci,release,security}.yml
```
The above is the target layout. Phase A ships five crates, CLI fixture examples, and the v1 schemas in specs/. Avoid empty placeholder crates; start with domain/engine/assertions/providers/CLI, add others when a use case requires them. Workspace dependency versions central; lockfile committed. Public types in domain; engine ports owned by engine, adapters implement them. CLI/app are thin, integration tests exercise shared application logic.

## ADRs to record before code
ADR-001 local-first/no default telemetry; ADR-002 engine isolation and adapter boundaries; ADR-003 stable versioned config/result and status semantics; ADR-004 safe deterministic-first judge pipeline; ADR-005 bounded scheduler and budget reservations; ADR-006 embedded UI + authenticated loopback; ADR-007 raw payload opt-in, retention and redaction; ADR-008 P0 no plugin/shell execution; ADR-009 license/package distribution pending owner confirmation.

## Work packages and dependencies
| WP | Work | Acceptance evidence | Depends |
|---|---|---|---|
| A1 | Workspace, domain types, config + schema | schema parity and invalid config tests | none |
| A2 | Offline target, deterministic assertions, gate | offline fixture pass/fail/error golden | A1 |
| A3 | CLI init/validate/run/report | subprocess exit codes and clean stdout | A2 |
| B1 | HTTP/OpenAI-compatible target, typed errors | wiremock, auth redaction, timeout, redirect tests | A2 |
| B2 | Judge adapter, rubrics, structured result | malformed output ERROR; adversarial evidence fixture | B1 |
| B3 | Scheduler, cost caps, repeat, cancellation | race/limit/resume tests, no duplicate keys | A2,B1 |
| C1 | SQLite migrations, report formats, baseline | migration, golden JSON/JUnit/HTML and comparison | A2,B3 |
| C2 | Authorized security checks and safety policy | synthetic canary tests, no live side effect | B2,C1 |
| C3 | Axum local API, dashboard | keyboard, SSE, CSRF, E2E run/filter/export | C1,C2 |
| D1 | CI, unsigned internal build validation, SBOM and documentation | Hosted OS matrix, audit/SBOM, fixture with network denied; release signing remains pending | A3,C3 |
| D2 | Benchmark, judge validation and design partner pilot | reproducible report, limits disclosed | D1 |
| E1 | Trace replay and RAG metrics | labeled fixtures and comparison | D2 |
| E2 | MCP contract testing and control server | isolated mocked MCP server, explicit allowlist | E1 |
| E3 | Python package | wheel matrix + same golden output | D2 |

## Release strategy
0.1 alpha = offline CLI + config/gate; 0.2 alpha = HTTP/judge/budget; 0.3 beta = dashboard/security/report; 1.0 only after interface stability, calibration and security review. Proposed scope estimates 6–8 weeks P0; P1 thereafter. Do not promise release dates before team capacity confirmed.

## Definition of Done for every change
Approved plan + acceptance tests → implementation → formatting/lint (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`) → offline tests (`cargo test --workspace --locked`) → UI lint/typecheck/build/E2E where relevant → dependency audit → updated docs/schema/changelog → record test evidence and remaining risk. Live tests require explicit opt-in and budget. No blanket `allow`, no invented passing evidence. Avoid unsafe Rust unless reviewed and documented. Keep CI secrets out of fork PRs. New dependencies require justification and license check.

Phase A planning, acceptance evidence and remaining limits are recorded in [the plan](testing/PHASE-A-PLAN.md) and [the verification record](testing/PHASE-A-RESULTS.md).

B1 implements the generic HTTP adapter in `rusteval-providers` and connects it to the engine and CLI. See [B1 planning](testing/B1-PLAN.md), [security ADR](adr/0002-authorized-http-target.md) and [B1 evidence](testing/B1-RESULTS.md).

B2 implements the bounded semantic judge adapter and deterministic result validation. See [B2 plan](testing/B2-PLAN.md), [judge ADR](adr/0003-bounded-semantic-judge.md) and [B2 evidence](testing/B2-RESULTS.md).

B3 implements bounded scheduling, strict cost preflight and interruption handling. See [B3 plan](testing/B3-PLAN.md), [scheduler ADR](adr/0004-bounded-execution-and-budget.md) and [B3 evidence](testing/B3-RESULTS.md).

C1 adds opt-in SQLite history, JSON/JUnit/HTML reports, and baseline comparison. See [C1 plan](testing/C1-PLAN.md), [storage/report ADR](adr/0005-local-storage-reports-baseline.md) and [C1 evidence](testing/C1-RESULTS.md). C1 acceptance checks pass.

C2 implements bounded synthetic security fixtures. See [C2 plan](testing/C2-PLAN.md) and [C2 evidence](testing/C2-RESULTS.md). C2 acceptance checks pass.

C3 adds a scoped local API/dashboard. See [C3 plan](testing/C3-PLAN.md), [dashboard ADR](adr/0006-loopback-dashboard.md) and [C3 evidence](testing/C3-RESULTS.md). Scoped C3 acceptance checks pass; architecture parity remains incomplete.

C3 lifecycle hardening adds eight-hour sessions, cooperative fixture-run cancellation, bounded replayable SSE, and a dashboard cancel control. Local workspace verification and dashboard fixture-run QA passed; hosted revalidation, browser cancellation interaction, and responsive/mobile checks remain pending. See [lifecycle plan](testing/C3-LIFECYCLE-PLAN.md), [ADR-0009](adr/0009-dashboard-session-and-event-lifecycle.md), and [verification](testing/C3-LIFECYCLE-RESULTS.md).

D1 CI foundations passed hosted acceptance, including the OS matrix, audit/SBOM, and network-denied fixtures. Release signing remains pending and is not configured. See [D1 plan](testing/D1-PLAN.md), [CI ADR](adr/0007-ci-supply-chain-evidence.md) and [D1 evidence](testing/D1-RESULTS.md).

D2 adds offline benchmark and judge-scorecard research tools plus a consent-first pilot kit. Hosted workflow validation passed on Ubuntu, macOS and Windows, with audit/SBOM and network-denied fixtures. Acceptance remains pending a blinded human-adjudicated judge corpus and an owner-authorized partner pilot. See [D2 plan](testing/D2-PLAN.md), [D2 judge scorecard contract](testing/D2-JUDGE-SCORECARD.md), [pilot kit](testing/D2-PILOT-KIT.md), [ADR-0008](adr/0008-d2-evaluation-evidence.md), and [D2 results](testing/D2-RESULTS.md).
