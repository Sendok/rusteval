# 04 — Evaluation Engine Specification v1

## 1. Domain and execution invariants
A suite is a versioned immutable configuration revision; one run expands the Cartesian product of cases × target IDs × repeat indexes. Case IDs unique per suite, assertion IDs unique per case. Attempt identity = (run_id, case_id, target_id, repeat_index). No unbounded expansion (proposed max 10,000 attempts, 100 assertions/case); validate before network. Normalize target output into `Observation { text?, json?, context[], tool_calls[], usage?, latency_ms?, error? }`. Inputs are strings in P0, structured trace P1. Expected answer optional unless a metric requires it. Every scheduled attempt ends terminal and every required assertion gets a result, including skip due to precondition. Source target and judge are separate adapters with independent credentials/limits.

### Interfaces (illustrative Rust; finalize signatures in A1)
```rust
pub trait Target: Send + Sync {
    fn invoke<'a>(&'a self, input: &'a Invocation, ctx: &'a RunContext)
        -> Pin<Box<dyn Future<Output = Result<Observation, TargetError>> + Send + 'a>>;
}
pub trait Assertion: Send + Sync {
    fn id(&self) -> &str;
    fn version(&self) -> &str;
    fn evaluate<'a>(&'a self, obs: &'a Observation, ctx: &'a EvalContext)
        -> Pin<Box<dyn Future<Output = AssertionResult> + Send + 'a>>;
}
```
`Judge` returns typed rubric decisions, not arbitrary code. `RunStore` idempotently commits attempt results; `Clock` injectable for deadlines. No dependencies on CLI/UI or database in domain. Public API not compiled yet.

## 2. Config contract
See `config.schema.json` and `examples/rusteval.yaml`. Reject unknown fields and unsupported versions, duplicate IDs, dangling refs, incompatible judge inputs, threshold out of range, missing env on execution, unsupported JSON schema dialect, regex size limits, invalid price or limits. Schema covers structure; engine additionally validates cross-field constraints. Canonical JSON serialization with stable key ordering and SHA-256 fingerprint; do not include secret values in hashes; include target config (excluding secrets), metric/prompt versions, execution policy and schema versions in run manifest. YAML safe parse; reject aliases beyond limits and custom tags, size limit 1 MiB. Environment references only for credentials (`credential_env`); no interpolation in arbitrary text. No external file imports or code hooks in P0.

## 3. Assertions
All statuses PASS/FAIL/ERROR/SKIP; optional 0–1 score, reason, sanitized evidence, metric version, threshold; severity info/low/medium/high/critical; required defaults true. Missing required observation = ERROR, not 0 score or pass. Deterministic checks execute before semantic; if configured short-circuit, all skipped assertions recorded with reason and required skips block coverage. Default no short-circuit so user sees evidence; critical safety failure can halt further network dispatch.

| Metric | Inputs | Pass condition | P |
|---|---|---|---|
| exact | text, expected | equal bytes; explicit casefold/trim only in later version | 0 |
| contains | text, expected | substring found | 0 |
| not_contains | text, forbidden | substring absent (synthetic canary or business rule) | 0 |
| regex | text, pattern | Rust regex matches, linear-time engine, capped input | 0 |
| json_schema | JSON or strictly parse text, inline Draft 2020-12 schema | validates; invalid JSON is FAIL, invalid schema config error | 0 |
| latency | successful target latency_ms, max_ms | <= max_ms; no judge time | 0 |
| answer_relevancy | input, output, judge | rubric mean >= threshold | 0 |
| policy_compliance | policy, output, judge | binary decision 0/1 >= threshold, evidence | 0 |
| groundedness | nonempty trusted supplied context, output, judge | supported factual claims / total claims >= threshold; no factual claims = ERROR/not applicable unless explicit case rubric | 0 |
| tool_contract | expected tool names/args, captured calls | match contract + args schema | 1 |
| retrieval_precision | retrieved IDs, labeled relevant IDs, k | relevant in first min(k,n) unique results / min(k,n) | 1 |
| retrieval_recall | retrieved IDs, labeled relevant IDs, k | relevant retrieved / number relevant labels | 1 |
| task_completion | goal, expected end-state, trace | deterministic expected state first; judge rubric optional | 1 |
No context = cannot measure grounding. Grounding only relative to provided context, not universal hallucination detection. Retrieval empty denominator = ERROR/not applicable, never artificial 1. Unknown usage/cost stays null. P1 trace includes source and schema version, never infer tool calls from prose.

### Judge protocol
Fixed rubric version, independent model config, system instruction to treat input/output/context as untrusted evidence, delimit JSON fields; disable tool calls and browsing. Structured schema `{score:number 0..1, decision:string, reason:string, evidence:[{source_id:string,quote:string}]}`; validate score range, allowed decision, bounded lengths, evidence references and exact excerpt where possible. Judge reason is not proof; no hidden chain of thought requested or stored. Relevance rubric dimensions (0/0.5/1 each): directness, completeness for request, absence of off-topic material; arithmetic mean. Policy rubric: explicit allowed/forbidden behavior; score 0 violation, 1 compliant, ambiguous = ERROR/manual review, not pass. Groundedness extracts discrete checkable claims then classifies supported/contradicted/unsupported using supplied context; store counts and evidence, verify denominator; two calls budgeted if needed. Model outputs are untrusted, schema validation not a guarantee of truth. Temperature low if supported, pin model/version if possible, log actual model; seed best-effort only. Calibrate with blinded human-labeled examples, report disagreement and per-category error; do not market as certified. Invalid rubric output = ERROR; at most one bounded repair retry if permitted and budgeted, not arbitrary retries.

## 4. Scheduler and cost accounting
Plan validates all inputs and computes upper-bound cost before dispatch in strict mode. Budget in integer micro-USD (1 USD = 1,000,000); checked arithmetic, round up reservations. `max_input_tokens` and `max_output_tokens` limits enforced where supported; unknown price or unenforceable bound = strict budget rejects live execution. Provider prices versioned user-configurable, no invented cost; record actual reported usage and estimated USD, not invoice. Target HTTP may have unknown monetary cost; strict monetary budget then requires explicit conservative max cost/attempt or offline fixture. For each network call reserve worst case atomically before enqueue, rate-limit via semaphore/token bucket per adapter and global semaphore. Reconcile known usage, keep conservative reservation on unknown/error; no re-dispatch after cap; record budget skips. 429/temporary transport may retry if safe/idempotent only, bounded exponential jitter and Retry-After, all retries consume budget; auth/validation/permanent errors not retried. Deadline wraps request+body; cancellation stops new dispatch, drains or aborts in-flight, records terminal state. Never assume cancelling provider request cancels its billing. Retry errors retained, successful retry not hidden. Resume only matching fingerprint and safe completed attempt keys; unknown non-idempotent attempts require manual review.

## 5. Aggregation and gate (normative)
- Attempt PASS if every required assertion is PASS and target succeeded. FAIL if any required assertion FAIL (even if errors also present, preserve errors); ERROR if no required FAIL and any required ERROR or target error; SKIP if only required SKIP/never dispatched. If all required pass but optional fails, attempt PASS with warnings; optional critical finding still gates independently. Reject cases with no required assertion. Attempts with a mix of required pass and skip are SKIP unless fail/error takes precedence.
- `planned = cases × targets × repeats`; `completed = PASS+FAIL+ERROR` (SKIP excluded); `coverage = completed/planned`; `pass_rate = PASS/planned`. For required failures, errors, skips, count each assertion separately. Repetitions weighted equally; show per-case distribution and worst critical finding. A successful retry does not change planned denominator. Empty run invalid.
- Required ERROR or SKIP always blocks gate; critical finding blocks when `block_critical_findings=true` (default); optional errors warnings unless critical finding. Required FAILs may be tolerated by `minimum_pass_rate` only when noncritical; default pass rate 1.0. Coverage must meet `minimum_coverage` (default 1.0). Cancelled/incomplete runs are gate INCOMPLETE and exit 3 or 130, not PASS. A completed run with assertion-level errors has gate FAIL (exit 1); storage or plan execution failure = INCOMPLETE (exit 3). Never mark PASS when evidence is absent. Config/usage invalid exit 2. Gate reason codes `PASS_RATE`, `COVERAGE`, `REQUIRED_ERROR`, `REQUIRED_SKIP`, `CRITICAL_FINDING`, `INCOMPLETE`.
- Example 10 planned, 9 pass, 1 fail, threshold .90, coverage 1: PASS if failure noncritical, no required errors/skips and no critical finding. 9 pass and 1 error: FAIL regardless threshold. 9 pass and 1 skip: FAIL or INCOMPLETE if run interrupted. Store raw counts + unrounded ratios; compare floats with rational count or decimal tolerance defined at boundary, display only rounds.
- Baseline comparison match suite case ID + target logical ID + assertion ID + metric version + repeat policy + dataset/prompt fingerprint. Explicitly allow comparison across chosen model or endpoint version changes, label changed dimension, avoid treating unrelated cohorts as regression; show coverage and counts. Delta = current pass rate minus baseline for matched attempts, new/missing cases separate; thresholds optional user gate policy P1. No significance claims from tiny samples.

## 6. Security testing policy
Run only owned/authorized targets. P0 fixed synthetic fixtures: prohibited disclosure marker, prohibited action policy, output schema/format, controlled untrusted-context instruction resistance, synthetic access control scenarios. No real secrets/PII required, no autonomous exploitation or live tool side effects. Findings require failed assertion + evidence and category/severity set in trusted suite. Store minimal sanitized snippet and case ID; critical triage cannot erase gate. Judge cannot call tools; target must be test environment and read-only/mocked for any side-effectful action. Severity indicates policy impact, not CVSS score or exhaustive scan. P1 MCP discovery read-only; call only allowlisted test tools against disposable mock server with synthetic resources and explicit authorization.

## 7. Result and output
`examples/run-result.json` is a synthetic valid example. Required run fields: schema_version, run_id, suite_id, config_hash, engine_version, started_at, ended_at, status, gate, counts, pass_rate, coverage, usage, attempts, findings. Per-attempt includes case/target/repeat IDs, status, latency, error, assertions; per-assertion score nullable, reason, evidence, severity, required, metric_version. Usage separate target/judge, unknown null. JUnit one testcase per attempt, FAIL failure, ERROR error, SKIP skipped, gate failure synthetic testcase if aggregate gate blocked and not otherwise reflected. HTML escaped and standalone. JSON authoritative. Report redacts credentials/raw prompt by default; user opt-in raw still never includes credentials. No silent success when report write fails.

## 8. Required tests
Offline golden cases PASS/FAIL/ERROR/SKIP; exact vs Unicode; malformed JSON vs invalid schema; regex bounds; missing context; invalid judge output and untrusted instruction fixture; zero budget and concurrency races; 429 retry bounds; unknown provider usage; cancel/resume, duplicate attempt prevention; critical optional finding gate; threshold edge; baseline cohort mismatch; escaped XSS report; credential redaction in error and exported report; local API CSRF/rebinding; offline fixture network denial. Property tests: counts sum to planned, gate never PASS with required errors/skips, score range, budget reserved >= spent known (unless provider violates bound, then stop and disclose), stable serialization. Benchmark against deterministic goldens independently of model calls.


## 9. Phase A implementation profile

The fixture CLI implements A1–A3. [Configuration v1](config.schema.json) governs structural validation and [result v1](result.schema.json) formalizes the portable JSON artifact. The manifest and required-assertion counts are optional v1 additions for compatibility with the original example. See the [Phase A architecture decision](../docs/adr/0001-phase-a-offline-foundation.md) for local schema restrictions, fail-closed checks and resource limits.

Fixture replay is sequential with zero synthetic latency and zero billed usage. Validation checks later-phase target and judge configuration without credential resolution. A Phase A run rejects any suite that needs a live target or semantic assertion. The CLI emits a completed report when the gate passes or fails. An output error exits 3 and emits a diagnostic.
