#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?pass the CellScript checkout}")
sdk=$(realpath "${CKB_SDK_ROOT:-$compiler/../ckb-sdk-rust}")
base=$(realpath -m "${COVERAGE_CACHE:-$repo/target/segment-coverage}")
mkdir -p "$base" "$repo/.deps"
stage=$(mktemp -d "$base/driver.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -x -C "$stage"
cd "$stage"
ln -s "$repo/.deps" .deps
./scripts/prepare.sh --node
./scripts/reference.sh
mkdir -p target/deps/cellscript target/deps/ckb-sdk-rust target/artifacts
git -C "$sdk" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -x -C target/deps/ckb-sdk-rust
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -x -C target/deps/cellscript
export CARGO_TARGET_DIR="$base/compiler"
cargo build --locked --manifest-path target/deps/cellscript/Cargo.toml -p cellscript --bin cellc
cellc="$CARGO_TARGET_DIR/debug/cellc"
"$cellc" research/authoring-v16/source/src/message.cell --entry-action verify --target riscv64-elf \
  --target-profile ckb --artifact-assurance independent -o target/artifacts/message.elf
"$cellc" verify-artifact target/artifacts/message.elf --verify-sources --artifact-assurance independent
echo 'a343516dc3e5671f7e0ed990e75aa88afcd21998ee567b2961c900f3bf5ef56d  target/artifacts/message.elf' | sha256sum -c -
sed -i 's@../.deps/cellscript/@../target/deps/cellscript/@; /\[dev-dependencies\]/a cellscript-artifact-checker = { path = "../target/deps/cellscript/crates/cellscript-artifact-checker" }' node/Cargo.toml
cp "$lab/node.lock" node/Cargo.lock
cp "$lab/segment.rs" node/src/segment.rs
sed -i '1a #[path = "segment.rs"] mod coverage;
 /verify::ordinary(ctx, &tx, msg.as_ref()/a\            coverage::ordinary(ctx, name, \&tx, msg.as_ref().map(|(i, m)| (*i, m.as_slice())))?;
 /ensure!(first == digests/a\    coverage::extension(ctx, \&before, \&after, digests)?;
 /"accepted {edit} change"/a\        coverage::refuse(ctx, \&before, \&packed_tx(\&changed)?, edit)?;
' node/src/receipts.rs
test "$(grep -c 'coverage::' node/src/receipts.rs)" -eq 3
export CARGO_TARGET_DIR="$base/replay"
export RUN_DIR="$stage/target/receipts"
mkdir -p "$RUN_DIR"
case "${2:-}" in
  --fresh)
    : "${CKB_BIN:?set CKB_BIN to the pinned integration binary}"
    cargo run --locked --manifest-path node/Cargo.toml ;;
  '') cp "$lab/signed.json" "$RUN_DIR/" ;;
  *) exit 2 ;;
esac
cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay receipts::replay_fresh_chain -- --ignored --exact --nocapture >"$RUN_DIR/coverage.log" 2>&1 || { tail -34 "$RUN_DIR/coverage.log" | cut -c1-250;exit 1; }
grep 'test result: ok. 1 passed' "$RUN_DIR/coverage.log"
test "$(wc -l < "$RUN_DIR/coverage.jsonl")" -eq 20
if [[ ${2:-} == --fresh ]]; then
  output=$(mktemp -d "$base/receipts.XXXXXXXX")
  cp "$RUN_DIR"/{signed.json,coverage.jsonl} "$output/"
  printf 'Fresh receipts %s\n' "$output"
else
  cmp "$lab/coverage.jsonl" "$RUN_DIR/coverage.jsonl"
  echo "All twenty message records reproduced."
fi
