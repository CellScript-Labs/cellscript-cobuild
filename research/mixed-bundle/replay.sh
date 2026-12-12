#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/mixed-bundle
"$lab/prepare.sh" "$@"
public_target=$(realpath -m "${CARGO_TARGET_DIR:-$PWD/target}")
export CARGO_TARGET_DIR=$(realpath -m "${BUNDLE_TARGET_DIR:-$PWD/target/mixed-cargo}")
[[ "$public_target" != "$CARGO_TARGET_DIR" ]] || { echo "Use distinct compiler build directories" >&2; exit 1; }
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked --manifest-path "$lab/Cargo.toml" --example cellc
cargo run --locked --manifest-path "$lab/Cargo.toml"
cmp "$lab/evidence.json" target/mixed-review/evidence.json
for profile in extra custom; do
  cmp "$lab/$profile.json" "target/$profile-review/evidence.json"
done
node "$lab/check.mjs"
export CARGO_TARGET_DIR="$public_target"
unset READER_RUN
cargo test --locked --manifest-path node/Cargo.toml placement::replay::readers -- --ignored --exact | tee target/mixed-review/readers.log
grep -Fq 'test result: ok. 1 passed;' target/mixed-review/readers.log
cmp "$lab/readers-groups.json" target/mixed-review/readers-groups.json
echo "Both admissions reproduced all six signed transactions and rejected the reversed order and stale raw commitments."
