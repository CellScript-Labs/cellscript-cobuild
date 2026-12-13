#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?supply the CellScript checkout}")
sdk=$(realpath "${2:?supply the CKB SDK checkout}")
: "${CELLC:?set CELLC to the absolute path of cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
saved="$lab"
case "${3:-}" in
  '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
  --repeat) [[ $# == 3 ]]; saved="$lab/repeat"; (cd "$saved" && sha256sum -c receipts.sha256) ;;
  --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?supply the pinned local node}" ;;
  *) exit 2 ;;
esac
cache=$(realpath -m "${SEGMENT_CACHE:-$repo/target/segment-approval}")
deps=$(realpath -m "${REFERENCE_ROOT:-$repo/.deps}")
mkdir -p "$cache" "$deps"
tree=$(mktemp -d "$cache/stage.XXXXXXXX")
trap 'rm -r -- "$tree"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -xf - -C "$tree"
cd "$tree"
ln -s "$deps" .deps
./scripts/prepare.sh --node
./scripts/reference.sh
mkdir -p target/deps/{cellscript,ckb-sdk-rust} target/artifacts target/receipts
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -xf - -C target/deps/cellscript
git -C "$sdk" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -xf - -C target/deps/ckb-sdk-rust
for mode in compiled independent; do
    elf=target/artifacts/message.elf
    "$CELLC" research/authoring-v16/source/src/message.cell --entry-action verify --target riscv64-elf \
        --target-profile ckb --artifact-assurance "$mode" -o "$elf"
    echo 'a343516dc3e5671f7e0ed990e75aa88afcd21998ee567b2961c900f3bf5ef56d  target/artifacts/message.elf' | sha256sum -c -
    if [[ $mode == independent ]]; then
        "$CELLC" verify-artifact "$elf" --verify-sources --artifact-assurance independent
    fi
    "$CELLC" gen-builder --target typescript --metadata "$elf.meta.json" -o "$tree/target/$mode"
done
sed -i 's@../.deps/cellscript/@../target/deps/cellscript/@; /\[dependencies\]/a cellscript-artifact-checker = { path = "../target/deps/cellscript/crates/cellscript-artifact-checker" }' node/Cargo.toml
cp research/segment-coverage/node.lock node/Cargo.lock
cp research/segment-coverage/segment.rs node/src/segment.rs
cp "$lab/approval.rs" node/src/
cp "$lab/append.mjs" research/wallet-coverage/
git apply --unidiff-zero --whitespace=error-all "$lab/driver.patch"
export SESSION_CHECK="$tree/research/wallet-coverage/append.mjs"
export CARGO_TARGET_DIR="$cache/host"
export RUN_DIR="$tree/target/receipts"
if [[ ${3:-} == --fresh ]]; then
    test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
    cargo run --locked --manifest-path node/Cargo.toml
else
    cp "$saved"/{signed.json,dispatch.jsonl} "$RUN_DIR/"
fi
cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
    receipts::replay_fresh_chain -- --ignored --exact --nocapture 2>&1 | tee replay.log
grep -Fq 'test result: ok. 1 passed; 0 failed;' replay.log
test "$(wc -l < "$RUN_DIR/coverage.jsonl")" -eq 20
test "$(wc -l < "$RUN_DIR/dispatch.jsonl")" -eq 4
cmp "$RUN_DIR/dispatch.jsonl" "$RUN_DIR/replay.jsonl"
node "$lab/results.mjs" "${3:-}"
if [[ ${3:-} == --fresh ]]; then
    output=$(mktemp -d "$cache/observed.XXXXXXXX")
    cp "$RUN_DIR"/{signed.json,coverage.jsonl,dispatch.jsonl} "$output/"
    (cd "$output" && sha256sum signed.json coverage.jsonl dispatch.jsonl >receipts.sha256)
    printf 'New evidence in %s\n' "$output"
else
    cmp "$saved/coverage.jsonl" "$RUN_DIR/coverage.jsonl"
fi
