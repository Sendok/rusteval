# B2 plan · Structured judge

## Scope

Add the compatible chat-completions judge adapter for answer relevance, policy compliance, and groundedness with supplied context. Keep the target and judge hosts separately authorized. Use a local mock only.

## Acceptance

- Validate structured score, decision, reason, and exact evidence quotes.
- Treat prompt, target output and supplied context as untrusted evidence.
- Reject malformed responses, invalid scores, inconsistent decisions, unknown sources, and invented evidence.
- Map ambiguous policy decisions and request failures to ERROR, never PASS.
- Compare relevance and groundedness scores to configured thresholds. Require binary compliant/violation decisions for policy checks.
- Verify judge authorization uses a separate exact origin and private-host consent.
- Verify JSON result schema, no raw judge reasoning, no secret or response leakage, and null unknown usage.
