#!/usr/bin/env bash
# Replay committed transactions against locally rebuilt, independently pinned programs.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:---saved}
case "$mode" in
  --saved|--live) ;;
  *) echo 'Use --saved or --live' >&2; exit 2 ;;
esac
./scripts/joint-build.sh
args=(--locked --features joint --manifest-path node/Cargo.toml)
cargo test "${args[@]}" joint::replay -- --test-threads=1 | tee target/joint-tests.log
grep -Fq 'test result: ok. 2 passed; 0 failed; 1 ignored;' target/joint-tests.log
if [[ $mode == --live ]]; then
  ./scripts/prepare.sh --node
  if [[ -z ${CKB_BIN:-} ]]; then
    (cd .deps/ckb && unset CARGO_TARGET_DIR && cargo +1.95.0 build --locked --bin ckb)
    CKB_BIN="$PWD/.deps/ckb/target/debug/ckb"
  fi
  export CKB_BIN
  RUN_DIR=$(mktemp -d "$PWD/target/joint-run.XXXXXXXX")
  export RUN_DIR
  printf 'Joint evidence directory %s\n' "$RUN_DIR"
  cargo run "${args[@]}" -- --joint
  cargo test "${args[@]}" joint::replay::fresh_joint_chain -- --ignored --exact | tee "$RUN_DIR/replay.log"
  grep -Fq 'test result: ok. 1 passed; 0 failed;' "$RUN_DIR/replay.log"
fi
