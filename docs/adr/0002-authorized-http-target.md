# ADR 0002 · Authorized generic HTTP target

Status: adopted for B1.

The HTTP target sends one JSON POST to the exact URL in a validated suite. It accepts only an exact origin explicitly passed through trusted CLI `--allow-origin` arguments. DNS is resolved before each client is constructed and pinned into the client. Loopback, private, link-local, multicast, unspecified, documentation and carrier-grade NAT addresses require separate `--allow-local-targets` consent. Redirects are disabled. TLS verification remains enabled. The response is bounded to 2 MiB and each request has a configured timeout. Credentials are resolved from the referenced environment variable only after origin and address authorization, placed in a Bearer header, and excluded from errors and artifacts. The adapter is synchronous and sequential in B1. OpenAI-compatible requests, retry/budget scheduling and a configurable host allowlist file remain future work.

Target errors are represented as completed attempt errors with sanitized reason codes. HTTP target usage is currently null in the run artifact. The adapter parses usage counters but their aggregate contract is deferred because per-request usage is not currently represented by the stable attempt schema.
