# D1 verification results

Status: **D1 acceptance passed** — hosted run 1 completed successfully across all required jobs.

## Changes

- Added least-privilege CI workflow with pinned checkout SHA, pinned Rust 1.93.0, Linux/macOS/Windows lint-test-release-build matrix, RustSec audit, CycloneDX SBOM generation, and fixtures in Docker `--network none`.
- Added `scripts/generate-sbom.sh`, which installs pinned `cargo-cyclonedx` 0.5.10 when needed and writes generated CycloneDX 1.6 JSON files under ignored `target/sbom`.
- Added no publish or release workflow. Release-mode artifacts are built unsigned only.

## Architecture

See [ADR-0007](../adr/0007-ci-supply-chain-evidence.md). All workflow permissions are `contents: read`; checkout credentials are not persisted.

## Tests and actual results

- `ruby -e 'require "yaml"; YAML.load_file(".github/workflows/ci.yml")'` — passed YAML parse.
- `./scripts/generate-sbom.sh` — passed; produced 8 CycloneDX 1.6 JSON files for workspace crates in `target/sbom` using generator 0.5.10.
- `sh -n scripts/generate-sbom.sh` and Ruby YAML parsing of `.github/workflows/ci.yml` — passed.
- `cargo fmt --all --check` — passed.
- `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` — passed.
- `cargo test --workspace --offline --locked` — passed, 37 Rust tests, 0 failures.
- `cargo audit --deny warnings` — passed; 239 dependency records scanned against 1,641 cached advisories, no findings.
- Machine-readable audit output: [cargo-audit-d1.json](artifacts/cargo-audit-d1.json), validated as JSON.
- `cargo +1.93.0 build --release --locked -p rusteval-cli --bin rusteval` — passed on the local macOS host in 3m 18s.
- Network-denied macOS fixture checks using `sandbox-exec -p '(version 1) (deny network*) (allow default)'`: pass fixture exited 0 (`Gate PASS · 2/2`); failing fixture exited 1 (`Gate FAIL · 1/2`). Both checks were repeated against `target/release/rusteval` and passed with the same outcomes.
- Linux Docker `--network none` test — not run locally because the host has no Docker; the corresponding hosted workflow job passed.
- `actionlint 1.7.12 .github/workflows/ci.yml` — passed.
- Hosted GitHub Actions run [#1](https://github.com/Sendok/rusteval/actions/runs/48973623080), commit `511826b1c961c6b71637362c8afbb6b6a7740478` — completed with conclusion `success` on 2026-12-12 12:30:09 UTC.
- Hosted matrix — `ubuntu-24.04`, `macos-15`, and `windows-2025` each passed format, Clippy, offline tests, and release CLI build.
- Hosted RustSec audit and CycloneDX SBOM generation — passed.
- Hosted Docker `--network none` fixture job — passing fixture succeeded; failing fixture returned the expected exit 1.
- Signing and publishing — intentionally out of D1 scope. Internal CI builds unsigned artifacts and does not publish them. Define signing and provenance before any release milestone.
- Machine-readable hosted run evidence: [github-actions-d1-run.json](artifacts/github-actions-d1-run.json).

## Manual QA checklist

- [x] Inspect workflow YAML structure and least-privilege permissions.
- [x] Run actionlint on the workflow.
- [x] Generate local SBOM set and confirm CycloneDX 1.6 metadata.
- [x] Verify pass/fail fixtures with macOS network sandbox.
- [x] Run hosted Linux/macOS/Windows matrix.
- [x] Verify passing and failing fixtures in the Linux network-denied container.

## Limitations

- The workflow has passed a hosted run; subsequent changes to the workflow still require CI validation.
- The container image tag is mutable; it is used only as an isolated runtime for fixtures, not as a distributed base image.
- No signature, package checksums, SBOM upload/retention, or provenance attestation is generated yet.
- C3 architecture gaps remain and prevent a release-readiness claim.

## Next milestone

D1 passed. D2 is next in the roadmap. Signing identity and package provenance remain release-readiness work; no package may be published from this workflow.
