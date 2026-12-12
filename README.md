# RustEval

**AI Quality & Security Engine**

Local-first AI production quality gate. **Never ship untested AI.**

**Brand:** RustEval · **Domain:** rusteval.com (user-selected; registration/trademark not verified)  
**Status:** A1–A3, B1–B3, C1–C3 and D1 complete; D2 hosted technical validation passed, human evidence and partner pilot pending · Blueprint V3

## Start here
1. [Product requirements](docs/01-PRD.md)
2. [Technical architecture](docs/02-ARCHITECTURE.md)
3. [Repository and delivery plan](docs/03-REPOSITORY.md)
4. [Evaluation engine specification](specs/04-EVALUATION-ENGINE.md)
5. [UI/UX specification](docs/05-UIUX.md)
6. [Interactive prototype](prototype/index.html) — open in a modern browser, no server needed; simulated data only.
7. [Configuration example](examples/rusteval.yaml), [config schema](specs/config.schema.json), [result schema](specs/result.schema.json), [result example](examples/run-result.json), [CI example](examples/github-actions.yml).
8. [AGENTS.md](AGENTS.md) — implementation instructions for Codex.

9. [Product positioning](docs/07-POSITIONING.md), [Go-to-market and publication](docs/08-GO-TO-MARKET.md), [Six product pillars and phased roadmap](docs/09-FEATURE-ROADMAP.md).

## Decision status
Confirmed: RustEval brand and selected domain. Proposed: Rust core, local-first/open-core, English UI, BYOK, Apache-2.0 core, optional commercial extensions and cloud. All numerical goals, dates and prices are hypotheses, not market facts. No name availability, trademark, or registration audit has been performed. The local fixture engine, provider adapters, reports, synthetic security fixtures and scoped dashboard implement work packages A1–C3. The dashboard includes session expiry, cooperative fixture-run cancellation, and bounded replayable SSE. Project/suite CRUD, provider settings, findings triage, and default durable history remain outside the implemented C3 scope. D2 hosted CI passed; acceptance remains pending an independently human-adjudicated judge corpus and an owner-authorized design-partner pilot. Publication requires owner approval.

## Run a local fixture suite

Build from this workspace with Rust 1.93.0. The first build may download the locked dependencies. The fixture commands run locally without credentials.

```sh
cargo build --locked -p rusteval-cli
target/debug/rusteval init
target/debug/rusteval validate --config rusteval.yaml --json
target/debug/rusteval run --config rusteval.yaml --json --output-dir rusteval-reports
```

The built-in suite passes with exit 0. Run the [failing fixture](examples/offline/failing.yaml) to exercise release blocking and see a synthetic critical finding.

```sh
target/debug/rusteval run --config examples/offline/failing.yaml --json
target/debug/rusteval report examples/run-result.json --json
```

To inspect a new run, pass the file written under `rusteval-reports/` to `report`. `--json` writes one JSON document to stdout and errors go to stderr. Exit codes are 0 for PASS, 1 for a blocked gate, 2 for invalid input or an unsupported run configuration, and 3 for operational failure. Any nonzero exit blocks a release. JSON reports contain IDs, status and static summaries. Use non-sensitive identifiers and synthetic suite content.

Phase A supports fixtures and deterministic checks. B1 adds generic HTTP targets using an explicit `--allow-origin` and separate `--allow-local-targets` consent for owned local or private test endpoints. Semantic checks use a configured compatible judge with separate `--allow-judge-origin` approval and local/private consent where applicable. See the [B1 verification](docs/testing/B1-RESULTS.md), [B2 plan](docs/testing/B2-PLAN.md), [B2 verification](docs/testing/B2-RESULTS.md), and [judge ADR](docs/adr/0003-bounded-semantic-judge.md).

Reports support `--format json|junit|html`. Baselines compare only matching suite and manifest cohorts. `run --database <path>` opts in to local SQLite history; evidence excerpts are removed from database copies. The local dashboard accepts only fixture-only suites and can be started with `target/debug/rusteval serve --config examples/rusteval.yaml`. History lasts only for the process unless `--database <path>` is provided. The launch token is printed once in the terminal and should be kept private.

## Quick prototype walkthrough
Open `prototype/index.html` → Launch demo → Projects → Test suites → New suite → Run evaluation (simulation) → Run detail → Security → Reports. Landing page also links to mock sign-in, documentation and pricing. No credentials or real provider calls are accepted. Demo settings and suites persist in browser localStorage where available; Reset demo restores fixtures.

## Research references (accessed 2026-12-09)
- DeepEval feature scope: https://deepeval.com/docs/introduction ; https://deepeval.com/docs/metrics-introduction ; https://deepeval.com/docs/evaluation-end-to-end-llm-evals
- Promptfoo CLI and red teaming: https://www.promptfoo.dev/docs/usage/command-line/ ; https://www.promptfoo.dev/docs/red-team/quickstart/
- Official Rust MCP SDK: https://rust.sdk.modelcontextprotocol.io/
- OpenTelemetry GenAI spans: https://github.com/open-telemetry/semantic-conventions-genai/blob/main/docs/gen-ai/gen-ai-spans.md (evolving; pin schema revision before adoption).
These are capability references, not proof of a competitive performance advantage.
