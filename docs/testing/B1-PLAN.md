# B1 plan · Generic HTTP target

## Audit and scope

B1 extends the Phase A CLI with the generic HTTP contract in spec 04. It accepts an exact suite endpoint and POSTs `{input, context, case_id}`. It validates a JSON response with at least one of `text` or `json`, accepts optional usage counters, and runs the existing deterministic checks against returned text. Transport failure, non-2xx, oversized body and malformed response become typed sanitized target errors and completed FAIL gates.

All live traffic requires a caller-controlled `--allow-origin`. Private and loopback endpoints additionally require `--allow-local-targets`. Tests use a disposable TCP mock on loopback and synthetic inputs only. No remote endpoint is contacted.

## Acceptance

- Verify HTTP adapter request and response contract with a local mock.
- Verify rejected origin and private address by default.
- Verify redirects, HTTP status errors, malformed response, response-size limit and timeout handling.
- Verify secret values and response contents never appear in errors or reports.
- Verify successful target output and usage reach evaluation artifacts safely.
- Verify target errors produce terminal attempts, visible gate failure and CLI exit 1.
- Verify fixture execution remains network-free. Run formatting, Clippy, workspace tests and RustSec review.
