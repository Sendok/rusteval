# ADR-0007: CI and local supply-chain evidence

Status: accepted for D1 implementation

## Context

D1 requires a repeatable cross-platform check, advisory scanning, SBOM evidence and a fixture run with networking disabled. The workspace pins Rust 1.93.0 and has no Git metadata in this checkout, so hosted workflow execution cannot be triggered here.

## Decision

Add a least-privilege GitHub Actions workflow for Ubuntu 24.04, macOS 15 and Windows 2025, pin `actions/checkout` to a full commit SHA, and run formatting, Clippy, tests and release-mode CLI builds with Rust 1.93.0. Run RustSec audit and CycloneDX SBOM generation on Ubuntu. Run the pass and fail fixtures inside Docker with `--network none`. Keep all jobs read-only and do not add a release/publish job. Generate SBOM files into ignored `target/sbom`.

## Consequences and limits

CI workflow content can be syntax parsed locally, but hosted OS behavior and Docker isolation require a GitHub Actions run. The workflow builds unsigned binaries only. No signing identity, release provenance, package publishing, or release trigger is configured. Unsigned internal build artifacts are acceptable for D1; signing and provenance must be designed before a release milestone. D1 remains open until hosted matrix and network-denied Docker fixture evidence are available.
