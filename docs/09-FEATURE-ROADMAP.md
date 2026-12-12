# 09 — Six product pillars and release boundaries

The six pillars define the long-term product identity, not six independent engines or an expanded P0. This document maps recent feature discussions onto the existing engineering PRD and work packages. Existing engine contracts and acceptance gates remain unchanged. P0 starts only with A1/A2/A3.

| Pillar | P0 (initial release) | P1/P2 expansion |
|---|---|---|
| LLM Evaluation | Exact/contains/regex/schema, relevance, policy, groundedness with supplied context, regression/baseline | Labeled correctness, richer rubrics, judge calibration and cross-model comparison |
| AI Security Testing | Authorized synthetic canaries and fixed policy fixtures, severity/evidence, gate | Broader curated packs, isolated tool permissions and versioned OWASP mapping; not autonomous exploitation |
| RAG Evaluation | Groundedness only when evidence supplied | Labeled retrieval precision/recall, citation checking, retrieval comparisons |
| AI Agent Evaluation | Not released | Trace replay, tool call/argument validation, multi-turn fixtures, state/task completion; multi-agent later |
| MCP Testing & Security | Not released | Isolated tool discovery/schema validation, allowlisted test calls, permission/auth cases; distinct from RustEval MCP control server |
| Performance & Benchmark | Latency, usage/cost where available, bounded concurrency, reproducible offline engine benchmark | Streaming TTFT/tokens per second where observable, load comparisons and instrumented local CPU/RAM |

Supporting features: P0 projects, test suites, local dashboard, run history, baseline comparison, reports JSON/HTML/JUnit, CLI, CI quality gate, fixture/HTTP/OpenAI-compatible adapters; P1 dataset management enhancements, native provider integrations as needed, Python SDK and MCP control server; P2 Node SDK, commercial workspace, scheduled runs, advanced reporting/PDF, playground if validated. Custom metrics beyond built-in rules, visual suite designer and additional providers require design and acceptance criteria before commitment. Use existing FR IDs and D/E work packages; do not infer all integrations from a provider name.

## Sidebar evolution
P0: Overview, Projects, Test Suites, Runs, Security, Reports, Providers, Settings. LLM checks and basic performance in suite/run detail. P1: add Datasets, RAG Evaluation, Agent Evaluation, MCP Testing, Benchmark and expanded comparison views when functional. Quality Gates may become its own policy view after validation. P2: Playground, Integrations, team settings as appropriate. Planned items must be labeled or hidden, never fake active functionality. Preserve V2 editorial design.

## Roadmap authority
The PRD and evaluation engine spec govern test semantics (including required failures/errors and critical findings). Architecture and repository work packages govern dependency order. Positioning/GTM govern truthful messaging, not technical implementation scope. If a later product idea conflicts with these contracts, record an ADR and request owner decision before changing the scope. Do not implement marketing automation or billing during Phase A.
