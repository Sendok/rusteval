# D1 milestone plan

## Scope and acceptance

Add repeatable CI for the locked workspace, cross-OS build/test matrix, RustSec advisory gate, CycloneDX SBOM generation, and a real fixture execution inside a Docker container with networking disabled. Prepare CI evidence only; do not publish packages, configure a release, or sign artifacts.

Acceptance: workflow syntax is valid; local script emits a CycloneDX SBOM; local workspace checks pass; Linux network-denied fixture reports PASS/exit 0 and failing fixture exits 1; hosted Windows/macOS/Linux matrix evidence exists before calling D1 complete.

## Environment constraints at implementation start

- This workspace has no Git metadata, so GitHub Actions cannot be triggered here.
- The current host is macOS and has no Docker or Linux network namespace utility. macOS `sandbox-exec` is available for a local network-denied fixture check; the Linux Docker job still requires a hosted run.
- Signing certificates/keys and release authorization are not available. D1 will build unsigned release binaries only; that is not a publishable release.
- C3 full architecture gaps remain tracked separately and block product release readiness.

The repository was subsequently connected to GitHub and the configured hosted workflow completed successfully. See [D1 results](D1-RESULTS.md) and the machine-readable [run evidence](artifacts/github-actions-d1-run.json).

## Implementation outline

1. Add least-privilege GitHub Actions with pinned action SHA and Rust 1.93.0.
2. Add local CycloneDX generation using a pinned generator.
3. Exercise fixture and failing fixture in `docker run --network none`.
4. Record local and hosted checks honestly; close D1 only after the hosted matrix and isolated fixture job pass.
