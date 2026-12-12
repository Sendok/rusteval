# D2 milestone plan

## Scope

Build reproducible evidence for deterministic offline throughput and semantic-judge validation. Prepare a consent-based design-partner pilot kit. Keep all execution local and synthetic; do not call a live judge, contact prospective partners, publish benchmark claims, or spend money.

### Existing blockers

- The PRD proposes 10,000 fixture assertions with p95 under 5 seconds and peak RSS under 150 MiB on a 4-core/8-GB reference machine, but it does not define CPU model, physical/logical core interpretation, affinity, or OS. Current local host is Apple M1, 8 logical CPUs, 8 GiB; results from it must be labeled with that hardware and cannot be presented as the PRD reference result. Pin the reference profile before comparing target pass/fail.
- B2 validates response structure and evidence, but there is no blinded, human-adjudicated corpus. Synthetic scorer tests can verify metrics code only; they cannot establish judge quality or the PRD's >=0.8 agreement target.
- The GTM plan's partner interviews/pilot require real participants and owner approval. No outreach or external data collection is authorized by this milestone request.

## Acceptance criteria

1. A standard-library-only benchmark runner creates a bounded deterministic 10,000-attempt fixture-only suite, executes the built CLI using a safe argument vector, validates gate/counts, and emits a machine-readable record with commit/toolchain, OS/architecture/CPU/RAM, workload, repetitions, warmup policy, raw wall times, p50/p95, peak RSS and explicit target comparison. It must never label an incomparable host as the reference machine. (The separate D1 network-denied container job supplies OS-level egress denial evidence.)
2. A standard-library-only judge-scorecard tool validates a documented, versioned human-label input contract and reports confusion matrices, exact agreement, coverage, per-rubric scores, and agreement uncertainty/limitations. Invalid labels, duplicate IDs, missing predictions, and empty strata fail closed. The report contains aggregate labels/counts only, not prompts, outputs, evidence, or secrets.
3. Unit tests use small explicitly synthetic rows to verify score calculations and invalid-input behavior; benchmark runner tests verify workload generation and CLI exit/count validation without performing a long benchmark.
4. A pilot kit states consent, synthetic-data preference, model/provider disclosure, retention, opt-out, owner, interview questions, run commands, and evidence capture. No participant is contacted in D2 implementation.
5. Workspace CI, offline tests, and dependency audit pass. If D2 technical evidence passes but no independently adjudicated corpus or approved partner pilot exists, report D2 as technically implemented but acceptance pending; never claim judge quality or product-market validation.

## Test-first implementation order

1. Add plan and ADR-0008 before behavior.
2. Add judge-scorecard contract and unit tests with hand-calculated synthetic expected metrics; verify tests fail before implementation.
3. Implement scorecard aggregation and validation.
4. Add benchmark generator/runner tests for size bounds, deterministic IDs/config, process failure, JSON schema/gate/count validation, and safe argument passing.
5. Implement benchmark runner and capture a real local run; compare only to the PRD target with hardware limits stated.
6. Write the pilot kit and evidence/consent checklist; mark external pilot as not performed.
7. Run format, Clippy, complete offline test suite, audit, scripts' tests, and CI; record actual outputs. The modified workflow must complete a hosted run before D2 can be accepted.

## Architecture and privacy

Keep research scripts in `scripts/`, benchmark outputs under ignored `target/`, and no new runtime dependency. The scorer consumes only anonymized item ID, rubric ID, gold label and predicted label. Benchmark input is generated, synthetic and ephemeral. No per-example judge traces are copied into scorecard artifacts. Any live judge calibration, user data, external partner interview, publication, or paid service needs explicit owner approval.

## Manual QA checklist

- Confirm generated benchmark config is deterministic and exactly 10,000 planned attempts.
- Run the bounded smoke benchmark and inspect the generated JSON for machine/workload metadata and no payload fields.
- Run the full benchmark; verify exit 0 and exact gate/counts.
- Hand-check scorecard confusion matrix and agreement using the synthetic fixture.
- Verify duplicate IDs and unknown labels fail without writing a scorecard.
- Review pilot kit for consent, opt-out, retention and non-certification language.

## Deferred acceptance evidence

- Human agreement/quality target remains pending a suitably blinded, independently adjudicated dataset and approved judge evaluation. Synthetic unit fixtures are not such evidence.
- Partner pilot remains pending owner-approved participant recruitment, consent, and actual feedback. No outreach is part of this implementation.
- Public benchmark comparisons remain prohibited until a reproducible cross-system protocol and owner approval exist.
