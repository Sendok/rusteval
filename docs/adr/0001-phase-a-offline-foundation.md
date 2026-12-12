# ADR 0001 · Phase A offline foundation

Status: adopted for the local Phase A milestone. Distribution and licensing remain owner decisions.

- Domain owns versioned configuration and result types. Engine owns preflight and gate aggregation. Separate crates own assertions and fixture observations. CLI owns filesystem, time and report serialization. Use synchronous sequential fixture replay. Async ports and scheduling arrive with adapters that exercise them.
- Use config v1 schema as the structural authority and validate semantic prerequisites separately. Restrict YAML to JSON-compatible values and reject anchors, aliases, tags, duplicate keys, deep nesting and multiple documents. Limit config to 1 MiB. Require explicit execution and gate fields as specified by config v1. The built-in suite uses the blueprint's default gate values.
- Preserve the example's result shape. Generated results include policy/version metadata and required-assertion counters. Fingerprint sorted parsed JSON with SHA-256. Never resolve environment values during validation. Store static summaries and identifiers in evidence. IDs are report metadata and must be chosen without sensitive content.
- Inline schemas use Draft 2020-12, with retrieval explicitly denied and references restricted to local JSON Pointers. Compile regex and schemas before fixture execution. Fixture latency and cost are defined as zero. Gate compares the unrounded f64 quotient with the f64 threshold.
- Failed categorized assertions produce findings. When critical-finding blocking is enabled, also block uncategorized required critical failures. Required ERROR and SKIP block regardless of threshold.
- JSON reports are optional on disk and written atomically without replacing files. Report validates an existing v1 artifact and preserves the recorded gate exit. Later-phase ADRs for judges, real scheduling, storage and UI accompany those work packages.
