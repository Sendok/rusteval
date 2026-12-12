# 07 — Product positioning and brand strategy

Status: recommended strategic baseline, pending owner approval except the confirmed brand RustEval and selected domain rusteval.com. This is not a claim of current product capabilities, domain registration, or market leadership.

## Category and promise
- Category: AI Quality & Security Engine.
- Market position: local-first AI production release quality gate.
- Main tagline: **Never ship untested AI.**
- Secondary campaign: Test AI before you trust it.
- Elevator pitch: “SonarQube for AI applications” (analogy only; not an affiliation or a replacement for static analysis).
- English-first brand; global market; Rust is the implementation advantage, not a limitation on audience.

## Target audience
Initial ideal customer: AI-native SaaS startups and software houses delivering AI applications to clients, with frequent prompt/model/config changes and existing CI. Users: AI engineers, QA, agent developers; integrators: DevOps/platform teams; champions: security and engineering leads; buyers: CTOs/founders. Enterprise governance is a later market. Validate with 15 interviews and 5 design partners before committing to paid expansion.

## Value proposition and competitive wedge
Evaluate behavior before deployment using versioned tests, evidence, reproducible deterministic checks, bounded semantic judges, regression comparison and CI-enforced policies. Local artifacts, explicit outbound consent, native CLI without Python/Node runtime, framework-neutral HTTP adapter, and cost control are proposed differentiators. Cloud judges may receive data. A passed gate is scoped evidence, not a guarantee of safety or correctness.

| Competitor | Established focus | RustEval hypothesis to validate |
|---|---|---|
| DeepEval | LLM metrics, evaluation and CI | Runtime-independent distribution and budget-bounded workflow |
| Promptfoo | Evaluation, red teaming and CI gates | Native CLI footprint, local workflow and evidence usability |
| Ragas | RAG and agent evaluation metrics | Release enforcement across heterogeneous targets |
| LangSmith | Agent engineering, tracing and evaluation | Local-first release gate without mandatory managed platform |
| SonarQube | Code quality/security gates | Complement static analysis with AI behavior tests |

Sources for competitor feature checks: https://deepeval.com/docs/introduction ; https://www.promptfoo.dev/docs/ ; https://docs.ragas.io/ ; https://docs.langchain.com/langsmith/ ; https://docs.sonarsource.com/sonarqube-server/ . Verify current capabilities before publishing comparisons. No superiority or exclusivity claim without measurement.

## Stage-specific messaging
| Stage | Public message | Required evidence |
|---|---|---|
| Pre-launch | Building a local-first AI quality and security gate | Prototype labeled demo; waitlist; roadmap |
| CLI alpha | Run reproducible AI regression checks locally | Offline fixture and executable CLI |
| P0 beta | AI regression and bounded security testing in CI | Working authorized HTTP adapter, judge, reports, gate and verified CI |
| P1 | Unified AI testing engine | Released RAG, agent and MCP features, each individually validated |
| P2 | AI production quality platform | Real team policies, audit, private deployment and operational support |

## Brand copy (English)
Hero: Never ship untested AI.
Subhead: Evaluate AI applications, catch regressions, and enforce release quality gates — from a single local-first developer toolkit.
Pre-launch CTA: Explore the demo / Join the waitlist. After release: Get started / View on GitHub (only working links).
Supporting promise: Your AI. Your data. Your infrastructure. Use qualified privacy language whenever external providers are involved.

Non-goals: model training, chatbot, generic cybersecurity scanner, workflow builder, universal hallucination detector or complete software QA replacement. Avoid fake testimonials, unverifiable claims, or presenting future modules as available. See 09-FEATURE-ROADMAP.md for the canonical mapping; engineering contracts remain in docs/01–05 and specs/04.
