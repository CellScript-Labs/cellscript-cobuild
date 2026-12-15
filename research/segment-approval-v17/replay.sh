#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout}")
sdk=$(realpath "${2:?provide a ckb-sdk-rust checkout}")
: "${CELLC:?provide an absolute path to cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
case "${3:-}" in
  '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
  --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned local integration binary}" ;;
  *) exit 2 ;;
esac
cache=$(realpath -m "${SEGMENT_CACHE:-$repo/target/segment-approval-v17}")
mkdir -p "$cache"
tree=$(mktemp -d "$cache/driver.XXXXXXXX")
trap 'rm -r -- "$tree"' EXIT
cd "$tree"
mkdir pinned
git -C "$repo" archive "$(cat "$lab/driver.rev")" research/segment-approval \
    research/checked-v17/{entries.json,translation.rev} | tar -xf - -C pinned
prior=pinned/research/segment-approval
git -C "$repo" archive "$(cat "$prior/driver.rev")" | tar -xf -
mkdir translation
git -C "$repo" archive "$(cat pinned/research/checked-v17/translation.rev)" src | tar -xf - -C translation
mkdir -p .deps target/deps/{cellscript,ckb-sdk-rust} target/artifacts target/receipts
for folder in ckb cobuild; do
  ln -s "$repo/.deps/$folder" ".deps/$folder"
  [[ -z "$(git -C ".deps/$folder" status --porcelain)" ]]
done
[[ "$(git -C .deps/ckb rev-parse HEAD)" == "$(cat node/ckb.rev)" ]]
[[ "$(git -C .deps/cobuild rev-parse HEAD)" == "$(cat upstream.rev)" ]]
cp "$repo/target/"{upstream,lock,otx-lock}.elf target/
sha256sum -c scripts/references.sha256
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -xf - -C target/deps/cellscript
git -C "$sdk" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -xf - -C target/deps/ckb-sdk-rust
ln -s "$tree/target/deps/cellscript" .deps/cellscript
for mode in compiled independent; do
  elf="target/artifacts/$mode.elf"
  "$CELLC" translation/src/message.cell --entry-action verify --target riscv64-elf \
      --target-profile ckb --artifact-assurance "$mode" -o "$elf"
  "$CELLC" verify-artifact "$elf" --verify-sources --deny-fail-closed \
      --expect-target-profile ckb --artifact-assurance "$mode"
  "$CELLC" gen-builder --target typescript --metadata "$elf.meta.json" -o "$tree/target/$mode"
done
cmp target/artifacts/{compiled,independent}.elf
cp target/artifacts/independent.elf target/artifacts/message.elf
node --input-type=module <<'NODE'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {readFileSync} from 'node:fs'
const entries = JSON.parse(readFileSync('pinned/research/checked-v17/entries.json'))
const rows = entries.filter(e => e.path === 'src/message.cell')
assert.equal(rows.length, 1)
const image = readFileSync('target/artifacts/message.elf')
assert.equal(rows[0].elf, createHash('sha256').update(image).digest('hex'))
assert.equal(rows[0].bytes, image.length)
NODE

sed -i 's@../.deps/cellscript/@../target/deps/cellscript/@; /\[dependencies\]/a cellscript-artifact-checker = { path = "../target/deps/cellscript/crates/cellscript-artifact-checker" }' node/Cargo.toml
cp research/segment-coverage/node.lock node/Cargo.lock
cp research/segment-coverage/segment.rs "$prior/approval.rs" node/src/
cp "$prior/append.mjs" research/wallet-coverage/
patch --batch --fuzz=0 -p1 <"$prior/driver.patch"
export SESSION_CHECK="$tree/research/wallet-coverage/append.mjs"
export CARGO_TARGET_DIR=${SEGMENT_NODE_TARGET:-"$cache/host"}
export RUN_DIR="$tree/target/receipts"
if [[ ${3:-} == --fresh ]]; then
  cargo run --locked --manifest-path node/Cargo.toml
else
  cp "$lab"/{signed.json,dispatch.jsonl} "$RUN_DIR/"
fi
cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
  receipts::replay_fresh_chain -- --ignored --exact --nocapture 2>&1 |tee replay.log
grep -Fq 'test result: ok. 1 passed; 0 failed;' replay.log
test "$(wc -l < "$RUN_DIR/coverage.jsonl")" -eq 20
test "$(wc -l < "$RUN_DIR/dispatch.jsonl")" -eq 4
cmp "$RUN_DIR/dispatch.jsonl" "$RUN_DIR/replay.jsonl"
node "$prior/results.mjs" "${3:-}"
node "$lab/check.mjs"
if [[ ${3:-} == --fresh ]]; then
  output=$(mktemp -d "$cache/observed.XXXXXXXX")
  cp "$RUN_DIR"/{signed.json,coverage.jsonl,dispatch.jsonl} "$output/"
  (cd "$output" && sha256sum signed.json coverage.jsonl dispatch.jsonl >receipts.sha256)
  printf 'New evidence in %s\n' "$output"
else
  cmp "$lab/coverage.jsonl" "$RUN_DIR/coverage.jsonl"
fi
