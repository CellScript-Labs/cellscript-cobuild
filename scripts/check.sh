#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/reference.sh
cargo run --locked
cargo test --locked --tests -- --test-threads=1
