#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
lab="$root/research/signing-transcript"
work="$root/target/transcript/$(cat "$lab/compiler.rev")"
cli="$work/cargo/debug/cellc"
# Build the pinned CLI and recheck the corpus before using the generated SDK.
"$lab/replay.sh"
if [[ ${1:-} == --fresh ]]; then
    ./scripts/prepare.sh --node
    export CKB_BIN="${CKB_BIN:?supply the pinned integration node}"
fi
study=$(mktemp -d "$work/chain.XXXXXXXX")
stage=research/mixed-bundle/policy
mkdir -p "$study/$stage" "$study/node" "$study/target/policy/src"
cp -R node/{src,Cargo.lock,Cargo.toml,ckb.rev} "$study/node/"
ln -s "$root/.deps" "$study/.deps"
ln -s "$root/docs" "$study/docs"
cp "$lab/identities.json" "$stage"/{encode,bind}.mjs "$study/$stage/"
cp "$stage/Cell.toml" "$lab/Cell.lock" "$study/target/policy/"
cp "$lab/receipt.cell" "$study/target/policy/src/main.cell"
cd "$study"
(
    cd target/policy
    "$cli" build --frozen --artifact stream-policy --artifact-assurance independent --target riscv64-elf
    "$cli" gen-builder --metadata build/main.elf.meta.json --target typescript -o sdk
)
export POLICY_PERSONALIZED=1 CARGO_TARGET_DIR="$root/node/target"
unset POLICY_OVERLAP
check() {
    export POLICY_RUN="$1"
    cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
        placement::stream::policy::replay::reviewed -- --ignored --exact --nocapture | tee "$1/review.log"
    grep -Fq 'test result: ok. 1 passed;' "$1/review.log"
    node --experimental-strip-types "$lab/check-node.mjs" "$1"
}
mkdir saved
cp "$lab/policy.json" saved/
check "$study/saved"
cmp saved/groups.json "$lab/groups.json"
mkdir repeat
cp "$lab/repeat/policy.json" repeat/
check "$study/repeat"
cmp repeat/groups.json "$lab/repeat/groups.json"
dirs=(repeat)
if [[ ${1:-} == --fresh ]]; then
    export RUN_DIR="$study/live"
    mkdir "$RUN_DIR"
    cargo run --locked --manifest-path node/Cargo.toml -- --policy
    check "$RUN_DIR"
    echo "Fresh signed replay in $RUN_DIR"
    dirs+=(live)
fi
node --input-type=module - "${dirs[@]}" <<'JS'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const read = dir => JSON.parse(readFileSync(dir + '/groups.json','utf8'))
const old = read('saved')
for (const dir of process.argv.slice(2)) {
  const fresh = read(dir)
  for (const [i,row] of fresh.entries()) {
    assert.notEqual(row.tx_hash,old[i].tx_hash)
    assert.notEqual(row.groups.lock.script,old[i].groups.lock.script)
    for (const key of ['policy','material_digest','witness_lengths','step']) assert.deepEqual(row[key],old[i][key])
    for (const key of ['mint','burn']) assert.deepEqual(row.groups[key],old[i].groups[key])
  }
}
JS
