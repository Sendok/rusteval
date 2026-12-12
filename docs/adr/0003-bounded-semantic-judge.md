# ADR 0003 · Bounded semantic judge

Status: adopted for B2.

Semantic assertions use an explicitly configured compatible chat-completions endpoint. Requests disable tools and browsing and ask for one bounded JSON response. All input fields are labeled as evidence. The judge endpoint requires its own exact --allow-judge-origin, separate from target origin approval. Private/local judges require the same distinct local-target consent flag.

The accepted response has score, decision, short reason, and exact quoted evidence entries. The score is finite and between 0 and 1. Policy decisions must be binary score 0 or 1, with ambiguous decisions becoming ERROR. Relevance and groundedness decisions must agree with the configured threshold. Evidence source IDs must identify input, output, or one supplied context item, and the quote must appear verbatim in that source. Unknown fields and malformed decisions fail closed. Judge responses and hidden reasoning are not persisted. Static summary reasons and verified quotes are included when a semantic assertion is recorded.

Groundedness measures support relative to supplied context only. It does not establish universal truth. No retry/repair, cost accounting, or concurrency is implemented in B2.
