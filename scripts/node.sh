#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/check.sh
./scripts/prepare.sh --node
if [[ -z ${CKB_BIN:-} ]]; then
  (cd .deps/ckb && unset CARGO_TARGET_DIR && cargo +1.95.0 build --locked --bin ckb)
  CKB_BIN="$PWD/.deps/ckb/target/debug/ckb"
fi
export CKB_BIN
RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
export RUN_DIR
printf 'Local evidence directory %s\n' "$RUN_DIR"
cargo run --locked --manifest-path node/Cargo.toml
cargo test --locked --manifest-path node/Cargo.toml receipts::replay_fresh_chain -- --ignored --exact | tee "$RUN_DIR/replay.log"
grep -Fq 'test result: ok. 1 passed; 0 failed;' "$RUN_DIR/replay.log"
