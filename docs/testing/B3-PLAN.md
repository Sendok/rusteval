# B3 plan · Bounded scheduler and cost preflight

## Scope

Expand attempts deterministically, execute them on a bounded worker pool, preflight strict worst-case cost ceilings before any target or judge request, retry only opted-in idempotent target transport failures, and propagate Ctrl+C as an incomplete run with undispatched attempts marked SKIP.

## Acceptance

- Bounded worker count respects configured concurrency and output order remains stable.
- Strict mode requires per-call ceilings for each live target and judge, checks multiplication/addition overflow and total budget before dispatch.
- Retries are capped by max_retries and require target idempotent=true. Calls remain within reserved worst-case ceiling.
- Cancellation stops queued dispatch, records skipped attempts and returns INCOMPLETE with exit 3.
- Existing fixture, HTTP, judge, report schema and gate tests still pass.
