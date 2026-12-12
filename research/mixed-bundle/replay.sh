#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/mixed-bundle
"$lab/prepare.sh" "$@"
export CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-$PWD/target/mixed-cargo}")
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked --manifest-path "$lab/Cargo.toml" --example cellc
cargo run --locked --manifest-path "$lab/Cargo.toml"
cmp "$lab/evidence.json" target/mixed-review/evidence.json
node "$lab/check.mjs"
echo "Both admissions reproduced both signed transactions and rejected the reversed order."
