# 05 — UI/UX Product Specification

## Design direction
Editorial developer workspace, adapted from the Open Design dating-web skill: https://github.com/nexu-io/open-design/blob/main/design-templates/dating-web/SKILL.md. Reference screenshot: https://github.com/nexu-io/open-design/blob/main/docs/screenshots/skills/dating-web.png (PNG could not be retrieved; design based on the published skill). Cream paper #F7F4EB, ink #252620, rules #D8D4C7, restrained rust #A94732, green #35634B and red #A13D31 for status. Georgia serif for display, editorial copy and large tabular metrics; system sans for controls; monospace for labels, IDs and commands. Thin rules, square or near-square corners, no decorative shadows or gradients. Ticker above a grouped 242px sidebar with italic wordmark and active dot. Overview: nine real fixture-derived KPIs, recent-run bar chart (not invented 30-day data), readiness and recent runs. Two-column KPI grid on mobile. Apply the same tokens to every public and workspace screen. Preserve English copy, clear primary actions and explicit simulation labels. Dark theme later after accessibility review.

## Information architecture
Public website: Landing → Features → Docs → Pricing → Download/local launch. Optional cloud sign-in/register mock (P2), never required for local evaluation. Local dashboard: Overview, Projects, Test suites, Runs, Security, Reports, Providers, Settings. Future Agent/MCP, RAG and team workspace shown as planned, not enabled P0. Context: project selector, search, new run, status. Responsive collapsible navigation.

| Screen | Content | Interaction / acceptance |
|---|---|---|
| Landing | headline, differentiators, code sample, product preview | launch demo, navigate docs/pricing; no fabricated testimonials |
| Auth (P2) | sign in/register concept, notice | demo only, no credential capture; skip local |
| Overview | pass rate, cases, findings, latency, trend, recent runs | period/filter navigation, run detail |
| Projects | list, create/select | select project scopes suites/runs/findings; empty state |
| Test suites | suite name, target, case count, type, revision | search, create/edit sample suite, run |
| Run setup | suite, target, budget, concurrency, consent preview | validate before run; no implicit external egress |
| Runs | statuses, gate, time, cost | filters, detail and compare |
| Run detail | gate reasons, assertion results, evidence, usage | filter results, inspect evidence, export |
| Security | findings, severity, case, status | triage finding, historical gate unchanged |
| Reports | run artifacts and baseline | JSON/HTML download concept, JUnit implementation P0 |
| Providers | fixture/local/cloud adapter profile | no keys in prototype; actual app env references, explicit host authorization |
| Settings | privacy, retention, theme/telemetry future | persist local preference, reset demo; actual purge explicit |

## Interaction requirements
Keyboard focus visible, button names, forms labeled, accessible status text, contrast, semantic table headers, small-screen horizontal scrolling for tables. No automatic live call on opening page. Run setup displays selected target and judge, cost estimate or unknown, authorization and egress. Actual execution shows queued/running/complete/cancelled; cancel action explicit. Empty, loading, error, offline and completed states designed; errors show remediation and never default to passed. Destructive purge uses confirmation. Reports explain synthetic/demo vs actual. Prototype uses static synthetic data and simulated deterministic result; no real backend, no API keys or account/auth/billing, no security scanner. The actual UI must share API contracts in architecture and run full accessibility/visual regression before release.

## V3 brand alignment
Preserve the V2 editorial design. Proposed hero: “Never ship untested AI.” Keep launch/demo and simulation labels. See 07-POSITIONING.md and 09-FEATURE-ROADMAP.md for messaging and phased navigation; do not enable unreleased modules.
