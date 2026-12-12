# ADR 0004 · Bounded execution and budget preflight

Status: adopted for B3.

A deterministic attempt list is consumed by at most execution.concurrency workers. Results are joined in the original case/target/repetition order. A shared atomic cancellation flag prevents queued attempts from starting. In-flight synchronous requests finish or reach their configured timeout. Undispatched attempts are persisted as SKIP and the run/gate is INCOMPLETE.

Strict budget mode rejects live plans without a per-call target and judge ceiling. It uses checked worst-case arithmetic over attempts, semantic assertions and retries before constructing clients or making requests. Idempotent targets can retry transport failures up to max_retries. Other target failures are terminal. A retry is budgeted as another full call. This is a conservative cap, not measured provider billing.
