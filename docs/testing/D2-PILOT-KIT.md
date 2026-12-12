# D2 design-partner pilot kit

Status: **prepared, not conducted**. No participant has been contacted and no feedback has been collected.

## Owner and purpose

Owner: RustEval product owner (assign before recruitment). Purpose: observe whether an AI application engineer can run a local fixture suite, understand the gate and evidence, and identify defects in a consented evaluation workflow. This is product research, not a security certification, model-quality guarantee, or sales commitment.

## Before inviting anyone

- Obtain explicit owner approval for recruitment, participant selection, session recording (default: do not record), data collection, and any compensation or spend.
- Share a written notice describing the purpose, session duration, data captured, storage location, retention/deletion date, contact, and opt-out method. Set a concrete retention period before collecting notes; the PRD's 30-day value is a proposal, not an approved policy.
- Obtain participant consent before starting. Participation is voluntary; they may stop or skip any question.
- Use RustEval synthetic fixtures by default. Do not request source code, customer data, secrets, prompts, or production traffic. A participant-owned staging target requires their explicit authorization, synthetic input, egress disclosure, and separate owner approval before any network test.
- Do not call a live judge/provider unless the owner separately approves the provider, endpoint, synthetic data, budget, and test window.

## Suggested 45-minute session

1. Explain current capabilities and limitations; show that the product runs locally and the default fixture makes no provider call.
2. Ask the participant to inspect `examples/rusteval.yaml`, run `rusteval validate --config examples/rusteval.yaml`, and run `rusteval run --config examples/rusteval.yaml --output-dir <temporary-directory>`.
3. Ask them to interpret the gate, attempt counts, required assertion evidence, and JSON/JUnit/HTML report options.
4. Observe confusion and errors without asking them to disclose proprietary data. Use the synthetic failing suite only if they agree to see a blocked gate.
5. Ask the feedback questions below; capture only consented, minimal notes.

## Interview questions

- What did you expect this run to prove, and what does the report actually prove?
- Which step was unclear or slower than expected?
- Would this result change a release decision? What evidence is missing?
- What configuration or report detail would you need in CI?
- Which limitations would prevent a safe trial on an authorized staging target?
- What should be removed, clarified, or prioritized before another session?

## Minimal note template

```text
Participant code (random, not initials):
Consent recorded (yes/no; do not proceed if no):
Session date (if consented):
Workflow completed / blocked:
Observed usability issues (no payloads or secrets):
Participant-stated interpretation:
Feature request / defect IDs:
Opt-out or deletion request:
Deletion due date (must be set before session):
```

Keep notes in an owner-approved access-controlled location. Do not put notes, contact details, recordings, or participant correspondence in this repository. Delete notes and any permitted recording on the agreed date, and record deletion evidence. Report participation and findings in aggregate only when consent permits; do not turn quotes into marketing claims without separate written approval.

## Readiness boundary

This kit does not authorize outreach or a pilot. C3 currently supports fixture-only dashboard runs, run history/filtering/report export, eight-hour sessions, cooperative run cancellation, and bounded replayable SSE. Project/suite CRUD, findings triage, provider settings, and default durable history are not implemented. Review these limits with the owner before inviting participants, and scope any session around the workflows that are implemented. Hosted CI validation passed for the latest lifecycle changes; browser cancellation interaction remains unverified. Do not describe that interaction as independently verified pilot-ready behavior.
