# ADR-0008: D2 evaluation evidence boundaries

Status: accepted for D2 local implementation

## Context

D2 calls for a reproducible performance report, judge validation and a design-partner pilot. The PRD's performance numbers are targets, not measured facts. Judge quality requires human-adjudicated labels; the repository currently has only protocol tests and no such corpus. A design-partner pilot entails external participants and data collection, which are not authorized by the coding request.

## Decision

Build local standard-library research tools: a synthetic offline fixture benchmark and an aggregate-only judge scorecard for anonymized gold/prediction labels. Keep all run outputs in ignored `target/`. State the reference hardware with every benchmark result, distinguish local measurements from PRD targets, and do not claim semantic quality from synthetic scorer tests. Prepare a consent-first pilot kit, but perform no recruitment, interviews, external judge calls, or publication.

## Consequences

This keeps implementation testable and offline without expanding the product runtime dependency surface. D2 can produce validated measurement tooling and a truthful local benchmark. D2 acceptance remains pending actual human-adjudicated judge evidence and owner-authorized partner pilot; no placeholder result can satisfy those criteria.
