# C3 milestone plan

## Scope and preflight findings

Implement the P0 local API and dashboard described by `docs/02-ARCHITECTURE.md` and `docs/05-UIUX.md`. Use the `prototype/index.html` and dashboard preview as visual reference, not production logic. Keep loopback-only access, same-origin requests, a single-use bootstrap secret, session cookie, CSRF protection, no CORS, and no file/shell endpoint. Integrate with real offline engine/storage rather than prototype sample data.

Preflight risks: the existing result store has no projects/suites/config persistence; CLI orchestration is currently in `main.rs`; no frontend build pipeline exists; Axum/async runtime is new dependency surface. C3 will first expose health, sanitized run history/detail/report and a controlled local fixture-run flow by reading a user-selected suite only through server startup configuration. Project/suite CRUD and generic file browsing are excluded until path and config ownership have a reviewed contract.

## Acceptance

Keyboard-accessible, responsive editorial dashboard; API refuses non-loopback binding; bootstrap token is single-use; state-changing routes require valid same-origin and CSRF/session; no wildcard CORS; API exposes only sanitized run metadata; run/filter/export E2E uses synthetic fixtures; SSE is bounded and does not replay unbounded history; security tests include host/origin and CSRF rejection.

## Sequence

1. Add `rusteval-server` and shared app services at the narrowest boundary.
2. Implement secure loopback startup and local session lifecycle before data routes.
3. Implement health, history/detail, report export, and an authorized fixture-only run request.
4. Build the small dashboard UI in line with the provided reference and accessibility requirements.
5. Add API and browser E2E/security evidence; only proceed to D1 after C3 acceptance review.
