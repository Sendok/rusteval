# 02 — Technical Architecture

## 1. System context
```mermaid
flowchart TD
  U[Developer / CI / local dashboard] --> C[CLI and local HTTP API]
  C --> A[Application services]
  A --> E[Evaluation core / planner / gate]
  E --> T[Target adapter]
  E --> J[Optional judge adapter]
  T --> F[Fixture or explicitly configured app]
  J --> L[Local or approved cloud model]
  A --> S[SQLite and redacted artifacts]
  A --> R[JSON / JUnit / HTML reports]
  P[Future team control plane] -. opt-in sync of selected metadata .-> A
```
P0 binary hosts embedded dashboard static assets and loopback API; build frontend in CI, not on consumer device. All execution locally; cloud LLM usage is explicit network egress, distinct from RustEval cloud. No cloud required. CI runs headless. P1 Python native extension uses same core; MCP control server calls application services, not arbitrary shell.

## 2. Layers and dependency rules
- `domain`: config/result models, IDs, status, gate rules, no IO; stable public types.
- `engine`: plan execution, bounded scheduling, assertion dispatch, budgets; interfaces `Target`, `Judge`, `RunStore`, `Reporter`, `Clock` for dependency inversion; no Axum/SQLx in core.
- `assertions`: deterministic and semantic implementations; metrics declare required input and version.
- `providers`: reqwest adapters for fixture, HTTP and OpenAI-compatible API, future native adapters. Secrets resolved outside core, no Debug/Serialize for credentials.
- `storage`: SQLx migrations, local SQLite WAL, single writer queue or bounded transactions. No lock while awaiting network. Artifacts path constrained to project root; atomic write temp + rename.
- `app`: orchestration, lifecycle, use cases; shared by CLI/API/SDK. `cli`: clap, output and exit codes. `server`: Axum, local session, SSE. `report`: presentation with escaping. `dashboard`: React/TS. No reverse dependency from core to adapters.

## 3. Stack decisions
| Area | Proposed | Notes |
|---|---|---|
| Toolchain | Rust stable, edition 2024 if dependency MSRV permits | Pin rust-toolchain and lockfile; verify on release matrix |
| Async | Tokio, async-trait or boxed futures | Object-safe async interfaces, cancellation token via tokio-util |
| HTTP | reqwest + rustls, Axum/Tower | disable redirects by default, TLS verify |
| Config | serde, serde_json, maintained YAML parser (evaluate serde_yaml replacement) | strict unknown fields, schema version; no executable YAML |
| CLI | clap | machine-readable mode, no secrets on argv |
| Metrics | regex, jsonschema, unicode-normalization where explicit | compile once, bounded input |
| Persistence | SQLx + SQLite | embedded migrations, transactions, WAL, foreign keys |
| Errors/logs | thiserror, anyhow at edges, tracing | structured redacted events |
| Secrets | secrecy/zeroize and OS credential store (optional) | env refs first; never persist key |
| UI | React, TypeScript, Vite, accessible component primitives | vendored fonts/system fonts; no remote CDN in offline release |
| Test | cargo nextest or cargo test, wiremock, proptest, insta, Playwright | offline tests required, live tests opt-in |
| Packaging | cargo-dist or release workflow, SBOM, checksums and signing | no unreviewed install script |
| P1 SDK | PyO3 + maturin, rmcp official SDK | pin compatible version; npm NAPI-rs later |

No package version asserted; resolve, lock, audit and test during implementation. Official MCP SDK: https://rust.sdk.modelcontextprotocol.io/ . OpenTelemetry GenAI schema evolves, so use versioned internal traces and optional mapping adapter later.

## 4. Execution sequence
```mermaid
sequenceDiagram
  participant UI as CLI/UI
  participant App
  participant Engine
  participant Target
  participant Judge
  participant DB
  UI->>App: validate and request run
  App->>Engine: immutable execution plan
  Engine->>DB: create RUNNING + attempt manifest
  loop bounded attempts
    Engine->>Engine: check budget / cancellation / rate
    Engine->>Target: invoke normalized request
    Target-->>Engine: response or typed error
    Engine->>Engine: deterministic assertions
    opt semantic checks permitted
      Engine->>Judge: structured rubric + untrusted evidence
      Judge-->>Engine: validated score/evidence or ERROR
    end
    Engine->>DB: commit attempt + results
  end
  Engine->>Engine: compute fail-closed gate
  Engine->>DB: finalize immutable summary
  App-->>UI: report + gate status
```
Target latency excludes judge time; measure via monotonic clock. Rate limits and concurrency separate per provider, global cap. Record retry attempts separately; avoid retry on non-idempotent targets unless explicitly opted in. On cancellation stop dispatch, cancel active work if possible, mark pending as skipped with reason, gate incomplete. Resume by stable attempt key and config fingerprint; do not silently reissue unknown side effects.

## 5. Local storage model
| Table | Fields (logical) |
|---|---|
| projects | id, name, created_at, path (normalized) |
| suites | id, project_id, schema_version, config_hash, redacted_config, created_at |
| runs | id, suite_id, status, gate, config_hash, engine_version, started_at, ended_at, counts_json, cost_microusd nullable, baseline_id nullable |
| attempts | id, run_id, case_id, target_id, repeat_index, state, latency_ms nullable, usage_json, response_digest, error_code nullable, UNIQUE(run_id,case_id,target_id,repeat_index) |
| assertion_results | id, attempt_id, assertion_id, metric_version, status, score nullable, threshold nullable, severity, evidence_json, reason |
| findings | id, run_id, attempt_id, category, severity, fingerprint, sanitized_evidence, triage_state |
| artifacts | id, run_id, rel_path, sha256, bytes, media_type, created_at |
| provider_profiles | id, kind, base_url, model, credential_ref, enabled (no secret value) |
| run_events | id, run_id, monotonic seq, type, sanitized_payload, created_at |
``runs`` final summary immutable; finding triage state editable as separate audit metadata (does not rewrite historical gate). Foreign keys cascade on explicit purge; sqlite secure deletion is not guaranteed for SSD/backups/WAL, disclose. DB location OS app-data; project `.rusteval/` artifacts optionally explicit, gitignore. Raw prompt/answer storage OFF by default; redacted excerpts limited, hashes can still be sensitive. Cache OFF P0; exact fixture replay uses captured approved payloads only, not hidden cloud cache.

## 6. Local API contract (v1 proposal)
| Method/path | Behavior |
|---|---|
| GET /api/v1/health | version, schema range, no secrets |
| GET/POST /api/v1/projects | list/create project |
| GET/POST /api/v1/projects/{id}/suites | list/create versioned suite |
| GET/PUT /api/v1/suites/{id} | view/new revision, optimistic version check |
| POST /api/v1/validate | config validation and egress/budget preview |
| POST /api/v1/runs | 202 + run_id, validated config revision, confirm egress, Idempotency-Key |
| GET /api/v1/runs?project_id=&cursor= | paginated sanitized summaries |
| GET /api/v1/runs/{id} | summary, gate reasons |
| GET /api/v1/runs/{id}/attempts | cursor/filter/status |
| GET /api/v1/runs/{id}/events | SSE; Last-Event-ID replay; bounded buffer |
| POST /api/v1/runs/{id}/cancel | idempotent request cancellation |
| GET /api/v1/runs/{id}/compare?baseline_id= | compare matching cohort |
| GET /api/v1/runs/{id}/report?format=json | JSON/JUnit/HTML attachment |
| GET /api/v1/findings?run_id= | filtered findings |
| PATCH /api/v1/findings/{id} | triage only, not gate override |
| GET/POST /api/v1/providers | credential references, no secret echo |
| DELETE /api/v1/runs/{id} | explicit purge; deny active run |
Error envelope `{error:{code,message,field?,request_id}}`; 400 malformed, 409 revision/conflict, 422 semantic validation, 429 capacity, 503 unavailable. Secret fields excluded from errors. All state-changing requests require same-origin CSRF token; loopback bind 127.0.0.1 by default, random session bootstrap token single use, HttpOnly SameSite cookie, strict Host/Origin checks, no wildcard CORS, no DNS rebinding. Browser session cannot access arbitrary files or spawn processes. CLI and CI call app services directly. Remote binding disabled P0.

## 7. Threat model and security controls
| Threat | Mitigation |
|---|---|
| Target/judge prompt injection | Treat returned data as untrusted; fixed rubric, schema output, no judge tools, independent deterministic evidence; human review for ambiguous cases |
| Data egress | Explicit target host and judge host consent, separate policy, display fields sent; no automatic cloud fallback |
| SSRF / redirect / DNS rebinding | Allowlisted exact origins, no redirects by default, resolve and validate addresses at connect time, block metadata/link-local, explicit loopback/private allowlist for local targets |
| Secret leakage | env/credential refs, header allowlist, redaction before logs/storage/export, synthetic canaries; no secret in command flags or report |
| Host compromise | P0 no arbitrary shell/plugin code, bounded body/depth/regex, path confinement, escaped HTML/CSP; P1 MCP isolated disposable test server, explicit tool allowlist and mock side effects |
| CI supply chain | pinned actions, cargo audit/deny, dependency review, SBOM, signed releases, no secrets for forks |
| Cost/DoS | budgets, upper token estimates, bounded concurrency/retries/body sizes, cancellation |
| Misleading score | distinguish FAIL/ERROR/SKIP; critical required errors fail closed; report evaluator versions, evidence and uncertainty |

## 8. Future control plane (P2, separate repo/private module if necessary)
Public site rusteval.com for docs/pricing/downloads. Optional account API, organization/project metadata, license verification, sync with explicit opt-in. Control plane could use Axum/Postgres, OIDC, hosted static frontend, encrypted secrets where applicable. No raw prompts/answers uploaded by default; client owns artifacts. Offline entitlement grace/revocation policy requires legal/product review. Cloud architecture not part of P0 build. No pricing/billing implementation yet.

## 9. Operational design
CLI exits 0 pass, 1 gate fail, 2 invalid config/usage, 3 incomplete/operational failure, 130 interrupt. CI nonzero blocks; explicit reports on failed/incomplete runs. Logs redact before disk, progress stderr, `--json` stdout machine-only. Use structured versioned events. Database migration backups and forward compatibility tests; refuse newer schema instead of destructive downgrade. Benchmarks separate target latency from engine overhead and judge overhead; reproduce with fixture and identical case counts.

## 10. Target adapter wire contract (P0)
Generic HTTP uses POST to the exact approved URL, JSON request `{input:string, context:string[], case_id:string}` with optional Bearer token from `credential_env`. Response JSON `{text?:string, json?:object|array|scalar, context?:string[], usage?:{input_tokens?:integer,output_tokens?:integer}}`; at least text or json required. Context used by grounding is trusted case context by default; target-returned context is separately labeled and not automatically treated as trusted. HTTP non-2xx and malformed envelope are typed target errors; maximum body proposed 2 MiB. `openai_compatible` uses an explicitly approved base endpoint and POST chat/completions with model, user message and configured token bound, validates first choice and optional usage; no tools/streaming in P0. Provider-specific unsupported parameter handling must be explicit, not silent. Fixture adapter returns `fixture_output` exactly with no network. For mixed fixture/live targets a fixture output must be present for every case used by fixture. Judge uses its own compatible endpoint and structured validation; no automatic fallback. Credential references and egress allowlist resolved from trusted local runtime settings; `validate` reports required settings, `run` denies unauthorized endpoints. Runtime config includes reviewed exact origin allowlist and explicit private/local host consent, not supplied by untrusted suite content.
