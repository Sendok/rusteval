# 08 — Go-to-market, marketing and publication plan

Proposed global strategy: open-source-led and product-led growth, technical content, plus founder-led B2B sales. This is a planning document, not proof of market demand. All prices, dates, targets and budget below are hypotheses. No account creation, publication, spend, scraping or messaging is authorized by this file.

## Funnel
Discovery (GitHub, search, communities) → install → first successful offline evaluation in under five minutes → recurring CI run → paid team/services if appropriate → advocacy. North star: weekly active evaluation projects with a completed actionable run. Use opt-in aggregate metrics only; never collect prompts, output or secrets by default. Measure acquisition source, quickstart completion, weekly repeat use, CI adoption and qualified leads. Stars/downloads are secondary proxies, not user counts. Review cohorts weekly.

## Distribution and publication
| Priority | Channel | Action / release condition |
|---|---|---|
| P0 | GitHub repo and Releases | Readable README, demo GIF, offline quickstart, license review, signed/checksummed artifacts, security policy, roadmap, contribution guide |
| P0 | crates.io / native binaries | Name availability, reproducible build and cross-platform tests before publishing |
| P0 | GitHub Marketplace / Actions | Tested CI action, trustworthy version pinning and reports on failures |
| P0 | LinkedIn | Founder-led posts, interviews and personalized B2B outreach |
| P0 | Hacker News / Show HN | Working product people can try, author-written technical post, no vote requests or automated submissions; https://news.ycombinator.com/showhn.html |
| P0 | Reddit | Relevant technical discussion; check rules of r/rust, r/LocalLLaMA, r/opensource and others before posting |
| P0 | Product Hunt | Public beta once onboarding and support are ready; no purchased votes; https://help.producthunt.com/ |
| P1 | PyPI, Homebrew, Docker Hub | Verified package/wheels or binaries and name availability; Python SDK per P1 roadmap |
| P1 | YouTube, DEV, Hashnode, X | Tutorials and reproducible experiments, not generic ads |
| P1 | This Week in Rust, Console.dev, daily.dev | Submit genuinely useful technical material, editorial acceptance not guaranteed |
| P1 | Hugging Face | Publish licensed synthetic datasets and reproducible evaluation artifacts |
| P1 | MCP Registry | Only after tested P1 MCP control server, review registry requirements |
| P2 | npm, WinGet, G2, Capterra, AlternativeTo | After distribution maturity and applicable eligibility |

GitHub target namespace and package names are unverified. Example install commands are prospective until tested. Do not require registration for the local quickstart. Publish in waves: private alpha → GitHub alpha → technical community → Show HN → Product Hunt beta → integration releases → commercial launch. Respect current community rules, avoid spam, fake engagement and undisclosed AI-generated posts.

## Website and SEO
Suggested routes: `/`, `/docs`, `/changelog`, `/pricing`, `/features/{llm-evaluation,ai-security,rag-evaluation,agent-testing,mcp-testing,benchmark}`, `/compare/{deepeval,promptfoo,ragas,langsmith,garak}`, `/integrations/{openai,claude,gemini,ollama,github-actions}`, `/tools`, `/benchmarks`, `/templates`, `/blog`. Future routes must label roadmap status; do not generate thin or misleading pages. Search hypotheses: LLM evaluation tools, AI testing framework, open source LLM evaluation, AI agent testing framework, MCP server testing, AI security testing, LLM regression testing, AI quality gate, local LLM evaluation, competitor alternatives. Validate impressions, search intent and competition using actual data before scaling content.

Free acquisition tools (after MVP): browser-side JSON/schema validator and YAML config builder first; then cost calculator with dated provider prices, MCP schema validator, AI security checklist; optional risk analyzer/test generator using BYOK or capped inference. Clearly describe limitations; no sensitive prompt ingestion by default. Each tool links to relevant docs and quickstart.

## Editorial and benchmark plan
Publish one original technical experiment per week when capacity allows. Repurpose it into a docs example, reproducible GitHub fixture, website article, founder LinkedIn post, video tutorial, and community discussion where permitted. Initial topics: regression tests in CI, testing an Ollama model offline, structured output validation, why AI quality gates fail closed, LLM judge cost/variability, authorized synthetic leakage tests, RAG/agent/MCP tutorials only when implemented. Use titles such as “RustEval vs DeepEval: a reproducible benchmark” only after completing the experiment. Record hardware, OS, versions, raw timings, corpus, identical workload, warm/cold runs, p50/p95, memory and error rates. Separate offline engine overhead from remote inference; no unsupported speed claims.

Hermes or other agents may draft research, code examples and website articles from verified test evidence; require editorial review, secret scanning, working links, citation checks and owner approval before publishing. Do not automate community posts or outreach against platform rules. Founder replies personally.

## Commercial discovery
Entry ICP: AI-native SaaS and software houses with existing CI and measurable release pain. Interview CTOs/AI leads about prompt regressions, policy leaks, evaluation costs and evidence needs. Recruit five design partners; propose scoped paid pilots only when methodology and delivery capability exist. Sample hypothesis pricing: Community free; Professional $149 one-time per defined major version (update policy TBD); Team $49/month/workspace; readiness assessment $499/project; authorized audit $1,500/project; CI implementation $3,000/project; enterprise custom. No billing/accounts in P0. Quote scope, permission, confidentiality, limitations and actual costs before offering services. No guarantee of outcomes. Avoid paid ads until activation/retention is demonstrated.

## 90-day roadmap (relative to kickoff; gates over dates)
| Days | Work | Acceptance / owner action |
|---|---|---|
| 1–15 | Brand, domain/namespace checks, website/waitlist, interviews | 15 interviews target; owner approves public claims and collection consent |
| 16–30 | Build in public, offline demo, technical content | Recruit 20–30 candidate testers; working fixture CLI before distribution |
| 31–45 | Private alpha, onboarding, feedback, benchmark | 5 design partners target; validated quickstart and triaged defects |
| 46–60 | Open-source launch, packages, technical community, Show HN | Release gate D1 or clearly scoped alpha gate; no unsupported features |
| 61–75 | Public beta, Product Hunt, tutorials, newsletter pitches | Beta quality evidence and support readiness |
| 76–90 | Paid pilots, commercial discovery, case studies with consent | 3 paid pilots aspirational; paid feature build contingent on demand |

Aspirational 90-day goals: 10k site visits, 1k stars, 1k installs, 300 activated users, 100 active projects, 30 paying customers, 10 contributors, 10 qualified leads, 3 paid pilots. Not forecasts. Earlier PRD activation/retention targets apply to measured cohorts. Establish baseline in alpha and revise targets monthly.

## Budget (IDR, 90 days; illustrative)
Domain 250k; hosting 500k; email 300k; AI demo/benchmarks 2m; optional newsletter sponsorship 3m; experiments 2m = Rp8.05m. Excludes engineering/founder labor, tax and other overhead; actual vendor prices unverified. No paid service without approval. Prioritize free channels initially.

## Launch readiness checklist
- [ ] Confirm domain control, trademark, org and package names; choose core/commercial license.
- [ ] Landing page, privacy notice, README, docs, public roadmap, support channel.
- [ ] Offline quickstart, tested CI example, secure packaging, versioned releases.
- [ ] Original technical content with reproducible evidence, explicit beta limitations.
- [ ] Design partners, onboarding feedback, issue triage and security contact.
- [ ] Owner approval for each public release, claims, pricing, paid pilot and spend.
