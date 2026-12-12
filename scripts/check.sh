#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/prepare.sh
cargo run --locked
cargo test --locked --tests -- --test-threads=1
