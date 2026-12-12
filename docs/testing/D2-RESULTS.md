# D2 verification results

Status: **hosted technical validation passed; D2 acceptance remains pending human-adjudicated judge evidence and an owner-authorized design-partner pilot.** No live judge or provider API was called. No partner was contacted.

## Changes

- Added `scripts/benchmark_offline.py`: generates a deterministic, bounded fixture-only workload, runs the built CLI through a safe argument vector, checks gate/counts, and records toolchain, commit/dirty state, binary SHA-256, machine metadata, raw timings, median, nearest-rank p95, and child-process RSS high-water mark.
- Added `scripts/judge_scorecard.py`: validates an aggregate-only label contract; calculates confusion matrices, exact agreement and Wilson interval, unweighted kappa, decision coverage, decisive accuracy, pass precision/recall/F1, three-class macro-F1, and per-rubric metrics. It rejects extra payload fields and omits item IDs from its output.
- Added 13 standard-library tests for metric arithmetic, undefined scores, invalid labels/IDs, benchmark size bounds, exact 10,000 workload construction, reference-profile safety, CLI failure/count validation, and safe argument-vector execution.
- Added a consent-first [pilot kit](D2-PILOT-KIT.md), scorecard [input/metric contract](D2-JUDGE-SCORECARD.md), and [ADR-0008](../adr/0008-d2-evaluation-evidence.md).
- Added the Python research-tool test command to the existing cross-platform CI matrix. That workflow edit has passed local `actionlint`; it has not yet run on hosted CI.

## Architecture and decisions

Research tooling stays in Python's standard library under `scripts/` and `tests/research/`; no runtime or workspace dependency was added. Generated benchmark configs and results live under ignored `target/`; the tracked evidence contains synthetic aggregate data only. See [ADR-0008](../adr/0008-d2-evaluation-evidence.md).

The judge scorecard measures agreement on supplied labels; it does not validate a judge by itself. The PRD's >=0.8 target requires blinded, independently adjudicated examples. A real design-partner pilot requires owner authorization and informed consent.

## Tests and actual results

- Test-first record: before implementation, the new Python test discovery failed with missing-module errors for both planned research utilities. After implementation, all 11 tests passed.
- `python3 -m unittest discover -s tests/research -v` — passed, 13 tests.
- `python3 -m py_compile scripts/benchmark_offline.py scripts/judge_scorecard.py tests/research/test_benchmark_offline.py tests/research/test_judge_scorecard.py` — passed.
- `python3 scripts/benchmark_offline.py --binary target/release/rusteval --attempts 10000 --concurrency 4 --warmups 1 --samples 100 --output target/d2/offline-benchmark.json` — passed; exact `PASS 10000/10000`, zero fail/error/skip.
- Local benchmark evidence: [d2-offline-benchmark.json](artifacts/d2-offline-benchmark.json). On Apple M1, macOS 14.8.7, 8 logical CPUs and 8 GiB RAM, 100 measured runs produced median 0.03096 s, p95 0.03934 s, and peak child RSS 20,676,608 bytes. The PRD's 4-core/8-GiB reference profile is underspecified (CPU model, core interpretation, affinity, OS), so the artifact sets reference comparison and target pass/fail fields to unavailable. These local observations are not a reference-target result or a speed claim.
- Benchmark CLI binary SHA-256 is recorded in the artifact. It was built at HEAD `511826b1c961c6b71637362c8afbb6b6a7740478`; `working_tree_clean` is false because the D2 research changes were in progress. The benchmark data identifies that source state explicitly rather than implying a clean tagged build.
- Scorecard CLI smoke test on three explicitly synthetic rows — passed; aggregate output reported 2/3 exact agreement, 2/3 decision coverage, and omitted item IDs. The aggregate-only [smoke artifact](artifacts/d2-judge-scorecard-smoke.json) is not a human label study and does not measure judge quality.
- `cargo +1.93.0 fmt --all -- --check` — passed.
- `cargo +1.93.0 clippy --workspace --all-targets --offline --locked -- -D warnings` — passed.
- `cargo +1.93.0 test --workspace --offline --locked` — passed, 37 tests, 0 failures.
- `cargo +1.93.0 audit --deny warnings` — passed; scanned 239 locked dependencies against 1,641 cached advisories, no findings. Machine-readable D2 audit evidence is in [cargo-audit-d2.json](artifacts/cargo-audit-d2.json).
- `actionlint .github/workflows/ci.yml` — passed locally before publication.
- Hosted GitHub Actions run [#2](https://github.com/Sendok/rusteval/actions/runs/48980714016), commit `05f2203b5175bdc3f63a52819cd6d860d60d9364` — completed with conclusion `success` on 2026-12-12. Ubuntu 24.04, macOS 15 and Windows 2025 each passed format, Clippy, workspace tests, Python research-tool tests, and release CLI build. RustSec audit/CycloneDX SBOM and Linux Docker `--network none` passing/failing fixture jobs also passed. Machine-readable run/job evidence: [github-actions-d2-run.json](artifacts/github-actions-d2-run.json).
- Hosted GitHub Actions run [#3](https://github.com/Sendok/rusteval/actions/runs/48981396478), latest branch commit `6b8767b86145b07efa47cc46cec94627d9880f40` — completed with conclusion `success`; all five jobs passed again after the hosted-run evidence was recorded.

## Manual QA checklist

- [x] Confirm deterministic generated suite plans exactly 10,000 assertions within config/attempt bounds.
- [x] Run 100-sample benchmark; inspect machine, toolchain, dirty-worktree marker, binary hash, counts and raw times.
- [x] Confirm incomparable host does not receive a PRD pass/fail result.
- [x] Hand-check synthetic confusion matrix, agreement, coverage, precision and recall.
- [x] Verify duplicate IDs, unknown labels, missing fields, empty rows and extra payload fields fail validation.
- [x] Review pilot kit for consent, opt-out, retention and no-certification language.
- [x] Run updated D2 workflow on hosted Ubuntu/macOS/Windows, security/SBOM, and network-denied fixture jobs.
- [ ] Evaluate a blinded, independently adjudicated judge corpus under owner-approved policy.
- [ ] Conduct a design-partner pilot after owner approval and participant consent.

## Remaining limitations and next milestone

D2 is not accepted. Hosted CI for the updated workflow is missing. No human-judged dataset exists, so judge agreement/quality is unknown. No partner pilot or product-market validation has occurred. The reference-machine performance target remains unverified. Do not proceed to E1 until the missing evidence and owner-authorized pilot requirement are reviewed and satisfied; do not publish comparative benchmark claims.
