# ADR-0007: CI and local supply-chain evidence

Status: accepted; D1 passed hosted CI on 2026-12-12

## Context

D1 requires a repeatable cross-platform check, advisory scanning, SBOM evidence and a fixture run with networking disabled. At implementation start, the workspace had no Git metadata; the owner later connected it to GitHub and enabled hosted verification.

## Decision

Add a least-privilege GitHub Actions workflow for Ubuntu 24.04, macOS 15 and Windows 2025, pin `actions/checkout` to a full commit SHA, and run formatting, Clippy, tests and release-mode CLI builds with Rust 1.93.0. Run RustSec audit and CycloneDX SBOM generation on Ubuntu. Run the pass and fail fixtures inside Docker with `--network none`. Keep all jobs read-only and do not add a release/publish job. Generate SBOM files into ignored `target/sbom`.

## Consequences and limits

Hosted run [#1](https://github.com/Sendok/rusteval/actions/runs/48973623080) passed on commit `511826b1c961c6b71637362c8afbb6b6a7740478`, including the OS matrix, advisory audit, SBOM generation, and network-denied Docker fixtures. The workflow builds unsigned binaries only. No signing identity, release provenance, package publishing, or release trigger is configured. Unsigned internal build artifacts are acceptable for D1; signing and provenance must be designed before a release milestone.
