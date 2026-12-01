#!/usr/bin/env bash
# semantic-release prepare step: bump the crate version and regenerate the demos.
set -euo pipefail
version="${1:?usage: release_prepare.sh <version>}"
sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
cargo check --quiet
make demo walkthrough
