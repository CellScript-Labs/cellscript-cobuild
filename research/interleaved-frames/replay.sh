#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?pass the CellScript checkout}")
base=$(realpath -m "${FRAMES_CACHE:-$repo/target/interleaved-frames}")
mkdir -p "$base"
study=$(mktemp -d "$base/study.XXXXXXXX")
trap 'rm -r -- "$study"' EXIT
cd "$repo"
(cd "$lab" && sha256sum -c receipts.sha256)
./scripts/prepare.sh --node
git archive "$(cat "$lab/driver.rev")" node docs research/mixed-bundle/policy research/mixed-bundle/sdk.rev | tar -xf - -C "$study"
cd "$study"
patch -p1 --batch --fuzz=0 < "$lab/node.patch"
ln -s "$repo/.deps" .deps
cp "$lab/identities.json" research/mixed-bundle/policy/
mkdir -p target/policy compiler
mkdir ckb-sdk-rust
git -C "${CKB_SDK_REPO:-$compiler/../ckb-sdk-rust}" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -xf - -C ckb-sdk-rust
cp -R "$lab"/{Cell.toml,Cell.lock,src} target/policy/
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -xf - -C compiler
export CARGO_TARGET_DIR="$base/compiler"
(cd compiler && cargo build --locked -p cellscript --bin cellc)
cli="$base/compiler/debug/cellc"
(
    cd target/policy
    "$cli" build --frozen --artifact stream-policy --artifact-assurance independent --target riscv64-elf
    "$cli" gen-builder --metadata build/main.elf.meta.json --target typescript -o sdk
)
export CARGO_TARGET_DIR="$base/node" POLICY_PERSONALIZED=1
unset POLICY_OVERLAP
check() {
    export POLICY_RUN="$1"
    cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
        placement::stream::policy::replay::reviewed -- --ignored --exact --nocapture | tee "$1/review.log"
    grep -Fq 'test result: ok. 1 passed;' "$1/review.log"
    node --experimental-strip-types "$lab/check-node.mjs" "$1"
}
for name in first second; do
    mkdir "$name"
    cp "$lab/$name/policy.json" "$name/"
    check "$study/$name"
    cmp "$name/groups.json" "$lab/$name/groups.json"
done
dirs=(second)
if [[ ${2:-} == --fresh ]]; then
    export CKB_BIN="${CKB_BIN:?supply the pinned integration node}"
    for name in live repeat; do
        export RUN_DIR="$study/$name"
        mkdir "$RUN_DIR"
        cargo run --locked --manifest-path node/Cargo.toml -- --policy
        check "$RUN_DIR"
        dirs+=("$name")
    done
fi
node --input-type=module - "${dirs[@]}" <<'JS'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const read = dir => JSON.parse(readFileSync(dir + '/groups.json','utf8'))
const old = read('first')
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
