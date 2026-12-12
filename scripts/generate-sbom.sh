#!/bin/sh
set -eu

tool_version=0.5.10
if ! command -v cargo-cyclonedx >/dev/null 2>&1; then
    cargo install cargo-cyclonedx --version "$tool_version" --locked
fi

mkdir -p target/sbom
find target/sbom -name '*.cdx.json' -type f -delete
cargo cyclonedx --format json --describe crate --spec-version 1.6
find crates -maxdepth 2 -name '*.cdx.json' -type f -exec cp '{}' target/sbom/ \;
find crates -maxdepth 2 -name '*.cdx.json' -type f -delete
test "$(find target/sbom -name '*.cdx.json' -type f | wc -l | tr -d ' ')" -ge 1
