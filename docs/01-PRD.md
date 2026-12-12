# 01 — Product Requirements Document

## 1. Product overview
RustEval is a local-first, cross-language evaluation and release-gating tool for LLM applications. It executes reproducible test suites, records evidence, evaluates deterministic and semantic criteria, surfaces bounded security findings, and reports a CI-compatible release decision. English-first UI/docs, global audience. Proposed primary tagline: Never ship untested AI. Secondary campaign: Test AI before you trust it. See docs/07-POSITIONING.md for positioning, docs/08-GO-TO-MARKET.md for publication, and docs/09-FEATURE-ROADMAP.md for six-pillar scope mapping. These extend product context without changing P0 acceptance requirements.

## 2. Problem and opportunity
AI teams often test output manually; a prompt/model change may break expected JSON, business rules, grounding or tool behavior without failing standard unit tests. AI judge scores can be costly, variable and misleading; evaluating API-based applications should not require adopting a specific agent framework. Existing products are strong: Promptfoo supports CLI/red-team/MCP workflows; DeepEval offers extensive semantic and agent metrics. RustEval is not a claim that these capabilities are absent. Validate the wedge: reproducible, budget-bounded, runtime-independent evaluation with local artifacts and transparent gates.

## 3. Personas and jobs to be done
| Persona | Job | Success |
|---|---|---|
| AI application developer | Test prompt or model changes | One suite and CI gate without rewriting app |
| QA engineer | Define evidence-based release checks | See failures, reproduce and export findings |
| AI security engineer | Check authorized app against synthetic policy fixtures | No real user data or external actions needed |
| Platform engineer | Enforce organization standards | Stable exits, portable artifacts, versioned contracts |
| Agent/MCP developer (P1) | Validate tool calls and task trajectories | Test in mocks, contract and permissions evidence |

## 4. Core user journeys
1. Install binary → `rusteval init` → edit config → `rusteval validate` → run fixture suite → inspect local report → configure authorized target → run CI gate.
2. Open local dashboard → choose project → create suite from template → review target, budget and data egress → run → inspect assertion evidence → fix in external editor → compare baseline.
3. CI: checkout trusted config, inject scoped secrets, run suite, upload redacted report, block deploy if exit nonzero. No live target on untrusted fork PRs.
4. P1: select agent trace / MCP fixture → explicitly allow mock tools → replay / contract test → inspect trajectory. Live side-effectful tools never default.

## 5. Functional requirements
| ID | Requirement | Priority | Acceptance criteria |
|---|---|---|---|
| FR-01 | Init, validate, versioned YAML | P0 | Invalid/missing fields identify path; no network during validate |
| FR-02 | Fixture, HTTP JSON, OpenAI-compatible adapter | P0 | Typed normalized response, usage optional, timeout/errors preserved |
| FR-03 | Deterministic assertions | P0 | Exact, contains, regex, JSON schema, latency, forbidden literal checks; reproducible offline |
| FR-04 | Semantic judge | P0 | Relevance and policy rubric; groundedness only with supplied context; score and evidence stored, invalid judge output=ERROR |
| FR-05 | Execution controls | P0 | Concurrency, rate limit, repeats, timeout, retries, cancellation, strict budget mode |
| FR-06 | Security fixtures | P0 | Synthetic canaries and business policy fixtures against owned targets; no claim of comprehensive security |
| FR-07 | Quality gate | P0 | Required failures/errors, critical findings, coverage and pass threshold block as specified in engine contract |
| FR-08 | Artifacts and reports | P0 | JSON, JUnit, escaped HTML; no secrets; run metadata and explicit skipped/errors |
| FR-09 | Local dashboard | P0 | Projects, suites, run wizard, runs, detail, findings, settings; no cloud login required |
| FR-10 | Baseline | P0 | Compare comparable suite/metric fingerprints and show changes; incompatible cohorts labeled |
| FR-11 | GitHub Actions integration | P0 | Exit code propagation and reports even on failure; fixture workflow offline |
| FR-12 | Explicit data retention | P0 | Default minimal evidence, purge and export; raw payloads opt-in; outbound consent |
| FR-13 | Python binding and MCP control server | P1 | Cross-language parity; read-only defaults and scoped execution |
| FR-14 | RAG metrics | P1 | Retrieval precision/recall with labeled IDs, faithfulness with context and evidence |
| FR-15 | Agent/trajectory evaluation | P1 | Expected tools, args schema, ordered/subset matching, multi-turn fixtures, task completion |
| FR-16 | MCP target testing | P1 | Tool discovery and schema validation, allowlisted test calls on isolated environment |
| FR-17 | Provider adapters | P1 | Native Anthropic/Gemini and Ollama API where needed; explicit capability matrix |
| FR-18 | Commercial workspace | P2 | Auth, entitlements, team RBAC, opt-in sync, audit, deletion and export |
| FR-19 | npm/WASM adapters | P2 | Only after cross-platform native API stabilizes |

P0 direct integration can exercise an HTTP endpoint implemented in any language. It does not inspect arbitrary source code or automatically establish real-world truth. P0 security uses fixed authorized test cases and deterministic canaries, not an autonomous exploitation engine. P1 advanced agent/MCP workflows are not marketed as released in P0.

## 6. Nonfunctional requirements and measurable goals
| Area | Proposed acceptance target |
|---|---|
| Installation | Signed/checksummed binaries for macOS arm64/x64, Linux x64/arm64, Windows x64; no Python/Node runtime needed for CLI |
| Offline | Fixture suite completes with network blocked; no telemetry by default |
| Startup | p95 <200 ms on reference machine for `--version`, record hardware, cold/warm separately |
| Throughput | 10,000 small fixture assertions with bounded memory; target p95 <5s and peak RSS <150 MiB on documented 4-core/8GB machine; benchmark not yet run |
| Reliability | Resume completed attempt IDs safely; zero silent skips; consistent gate and JSON/JUnit outputs |
| Safety | Only explicit target, no auto-discovery; no unsafe tool calls; protect secrets at serialization boundaries |
| Accessibility | Keyboard workflows, semantic labels, contrast >=4.5:1 normal text, no color-only state, responsive 360–1440 px |
| Data | SQLite local store; configurable retention (proposed 30 days); zero required cloud data |

## 7. Product analytics and success metrics (opt-in only)
North-star: weekly projects with a completed, actionable evaluation run. Activation: user runs fixture within 5 minutes; target 70% of observed onboarding cohort. Retention: weekly active projects with second run after 7 days; target 30%. Quality: 100% deterministic fixture agreement against golden corpus, 0 false pass on critical fixture, 100% error visibility. Judge validation: blinded labeled corpus with human adjudication, per-metric precision/recall/agreement and bias slices; initial target >=0.8 agreement on defined binary rubric, not claimed. Commercial discovery: 15 interviews, 5 design partners, 3 pilot users with recurring CI. Consent before collecting product metrics; aggregate opt-in only, no prompts or answers in telemetry.

## 8. Scope boundaries
Non-goals: build/train LLM, general app pentest, universal hallucination detector, observability platform replacing all tracing, arbitrary agent execution, automatic patching, full promptfoo parity, hosted inference or billing in P0. A passing run is scoped evidence, not certification or guarantee.

## 9. Business and GTM
Proposed Apache-2.0 core, pending license review. Community: CLI/SDK, local reports and basic checks. Professional: proposed $149 one-time for a defined major release, advanced packs and analytics; clarify update terms. Team: proposed $49/month/workspace starting point, collaboration and history sync. Enterprise: on-prem/RBAC/SSO/support. Pricing is a discovery hypothesis; no billing or accounts in P0. Launch with open fixture benchmarks, GitHub repo, docs, sample CI, reproducible comparison versus relevant competitors. Avoid claims of faster LLM inference; compare offline parsing, process startup, resource footprint and feature coverage on same test cases.

## 10. Delivery gates
A: foundation + offline suite; B: real HTTP and judge + budgets; C: local dashboard/report and security checks; D: CI packaging, docs and benchmark; E: P1 agent/MCP. Estimates 6–8 weeks P0 for experienced team with existing skills, subject to implementation validation. Release requires clean CI, security review, migration test, reproducible sample, no P0 known critical bug, documentation and cross-platform artifact verification. P0 may ship in CLI alpha first, UI beta after.

## 11. Risks / unresolved decisions
- LLM judge bias and variability: structured rubric, evidence, human goldens, repetitions and disagreement visible.
- Cost explosion: caps, rate limits, no unbounded retry; warn provider prices vary, strict budget denies unknown pricing.
- Privacy leakage: default redaction, explicit external egress; redaction not perfect, use synthetic data.
- Market competition: benchmark and interviews before paid build.
- Brand/domain/trademark: user selected domain; verify registration, trademark, package names before release.
- Commercial license, jurisdiction, provider support, retention, pricing and roadmap pending owner sign-off.
