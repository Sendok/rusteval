# B1 verification record

## Scope

B1 adds the generic HTTP target for owned or explicitly authorized applications. Requests are JSON POSTs with `input`, `context`, and `case_id`. Responses require `text` or `json` and may include token usage. The engine applies its existing deterministic checks to response text. Unknown target usage remains null in reports. Each request uses the suite timeout.

Every HTTP run requires a caller-supplied exact `--allow-origin`. Loopback, private, link-local, multicast, documentation, and carrier-grade NAT addresses additionally require `--allow-local-targets`. DNS results are pinned to the HTTP client. Redirects are disabled, TLS verification is enabled, and response reads stop at 2 MiB. Credential references are resolved after authorization and secret values do not enter error text or report artifacts.

## Actual checks

Run on macOS arm64 with Rust 1.93.0.

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings`
- `cargo test --workspace --offline --locked`
- `cargo audit --db <local-advisory-db> --no-fetch --deny warnings --json`

## Local mock acceptance checklist

- [x] Validated exact-origin authorization and private-target consent.
- [x] Confirmed POST path and JSON request fields against a TCP mock.
- [x] Parsed response text and optional input/output usage at the adapter boundary.
- [x] Rejected non-success status, redirect, malformed JSON and oversized body with typed errors.
- [x] CLI returned exit 2 without authorization and exit 0 for an approved local mock.
- [x] Validated generated HTTP run against the result v1 JSON Schema. Unknown usage remained null.
- [x] Tested only synthetic content on loopback. No external model or service was called.

## Limitations

B1 handles sequential generic HTTP calls. OpenAI-compatible wire format, response streaming, retries, cancellation, concurrency, live monetary budgets, and transport usage aggregation are pending their assigned packages. B1 report records target usage as null because the core does not yet aggregate target usage from the adapter. Local origin consent is explicit CLI input and must come from trusted workflow configuration.

## Next package

B2 adds a judge adapter only after its rubric and trust boundaries are reviewed. It must use local mocks and synthetic data.
