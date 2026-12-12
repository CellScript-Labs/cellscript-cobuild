#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
case ${1:---ordinary} in
  --ordinary) mode=(); replay=receipts::replay_fresh_chain ;;
  --placement) mode=(--placement); replay=placement::replay::fresh ;;
  --stream-reviewed) mode=(--stream-reviewed); replay=placement::stream::replay::fresh ;;
  --stream) mode=(--stream); replay=placement::stream::replay::fresh ;;
  --mixed) mode=(--mixed); replay=placement::mixed::replay::fresh ;;
  *) echo 'Use --ordinary, --placement, --stream, --stream-reviewed or --mixed' >&2; exit 2 ;;
esac
./scripts/check.sh
if [[ ${1:-} == --stream-reviewed ]]; then
  research/mixed-bundle/stream/replay.sh --build-only
fi
./scripts/prepare.sh --node
if [[ -z ${CKB_BIN:-} ]]; then
  (cd .deps/ckb && unset CARGO_TARGET_DIR && cargo +1.95.0 build --locked --bin ckb)
  CKB_BIN="$PWD/.deps/ckb/target/debug/ckb"
fi
export CKB_BIN
RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
export RUN_DIR
printf 'Local evidence directory %s\n' "$RUN_DIR"
cargo run --locked --manifest-path node/Cargo.toml -- "${mode[@]}"
cargo test --locked --manifest-path node/Cargo.toml "$replay" -- --ignored --exact | tee "$RUN_DIR/replay.log"
grep -Fq 'test result: ok. 1 passed; 0 failed;' "$RUN_DIR/replay.log"
