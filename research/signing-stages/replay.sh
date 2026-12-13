#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
lab=research/signing-stages
study=$lab
work=$root/target/stages
features=()
if [[ ${1:-} == --cpc ]]; then
    study=$lab/cpc
    work=$root/target/cpc
    features=(--features cpc)
    shift
fi
[[ $# -le 1 ]] || exit 2
mkdir -p "$work"
case ${1:-} in
    --fresh) ./scripts/prepare.sh --node
        export CKB_BIN="${CKB_BIN:?supply the pinned CKB integration binary}" ;;
    "") ;;
    *) exit 2 ;;
esac
temp=$(mktemp -d "$work/replay.XXXXXXXX")
trap 'find "$temp" -depth -delete' EXIT
mkdir -p "$temp/$lab" "$temp/node/src" "$temp/target/stages"
cp -R "$lab"/{src,approval,Cargo.toml,Cargo.lock,compiler.rev,examples} "$temp/$lab/"
if [[ $study != "$lab" ]]; then
    mkdir "$temp/$study"
    cp -R "$study"/{src,Cell.toml,Cell.lock,compiler.rev} "$temp/$study/"
fi
cp node/ckb.rev "$temp/node/"
cp node/src/chain.rs "$temp/node/src/"
if [[ ${1:-} == --fresh ]]; then ln -s "$root/.deps" "$temp/.deps"; fi
extract() {
    local name=$1 remote=$2 rev=$3
    [[ $rev =~ ^[0-9a-f]{40}$ ]]
    local cache=$work/$name.git
    [[ -d "$cache" ]] || git init --quiet --bare "$cache"
    if ! git -C "$cache" cat-file -e "$rev^{commit}" 2>/dev/null; then
        git -C "$cache" fetch --quiet --no-tags --depth 1 "$remote" "$rev"
    fi
    if [[ $name == fiber ]]; then
        git -C "$cache" show "$rev:deps/auth" > "$temp/auth"
    else
        mkdir "$temp/target/stages/$name"
        git -C "$cache" archive "$rev" | tar -xf - -C "$temp/target/stages/$name"
    fi
}
extract cellscript "${CELLSCRIPT_REPO:-https://github.com/CellScript-Labs/CellScript.git}" "$(cat "$study/compiler.rev")"
extract ckb-sdk-rust "${CKB_SDK_REPO:-https://github.com/nervosnetwork/ckb-sdk-rust.git}" "$(cat "$lab/sdk.rev")"
extract fiber "${FIBER_REPO:-https://github.com/nervosnetwork/fiber-scripts.git}" "$(cat "$lab/fiber.rev")"
cd "$temp"
export CARGO_TARGET_DIR="$work/cargo" AUTH_BIN="$temp/auth"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked "${features[@]}" --manifest-path "$lab/Cargo.toml" --example cellc --bin cobuild-signing-stages
for id in a b; do
    export RUN_DIR="$temp/$id"
    mkdir "$RUN_DIR"
    if [[ ${1:-} == --fresh ]]; then
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages"
        cp "$RUN_DIR/receipt.json" "$work/fresh-$id.json"
    else
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages" "$root/$study/$id.json"
        cmp "$RUN_DIR/receipt.json" "$root/$study/$id.json"
    fi
    for mode in developer architect; do
        (
            cd "$RUN_DIR/bundle/$mode-sdk"
            cp "$root/$study/check.mjs" .
            node --experimental-strip-types check.mjs
        )
    done
done
node --input-type=module - "$study" <<'JS'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const [a,b] = ['a','b'].map(id => JSON.parse(readFileSync(id+'/receipt.json')))
assert.equal(a.elf,b.elf)
assert.notEqual(a.deployment.tx_hash,b.deployment.tx_hash)
const cpc = process.argv[2].endsWith('/cpc')
const identities = [...a.owners,...b.owners].map(x => Buffer.from(x).subarray(0,20).toString('hex'))
assert.equal(new Set(identities).size, cpc ? 12 : 6)
if (cpc) {
  assert.notEqual(a.initialize.sessions[0].policy, b.initialize.sessions[0].policy)
  for (const record of [a,b]) {
    assert.equal(Object.keys(record.controls).length, 16)
    const steps = ['initialize','migrate','hybrid','rotate','exercise'].map(name => record[name])
    const messages = steps.map(tx => tx.sessions[0])
    assert.equal(new Set(messages.map(m => m.policy)).size, 1)
    assert.equal(new Set(messages.map(m => m.context)).size, 5)
    assert.deepEqual(messages.map(m => m.members.map(k=> k.algorithm)), [[0],[0,7],[7,0],[0,7,0,7],[0,7]])
    for (const [i,tx] of steps.entries()) {
      const [dev, arch] = tx.sessions
      assert.deepEqual({...dev,mode:'independent'}, arch)
      assert.ok(Number(tx.cycles) <= [3400000,5000000,5000000,8000000,5000000][i])
      const [wallet, policy] = tx.groups
      assert.equal(wallet.cycles+policy.cycles,Number(tx.cycles))
      assert.equal(policy.images.length,dev.members.length+1)
      assert.ok(policy.images[0].elf_bytes <= 25000 && policy.images[0].stack_bytes <= 32768)
      for (const g of tx.groups) {
        const vm = g.images.reduce((n,m) => n+m.instruction_cycles+m.synchronous_syscall_cycles,0)
        assert.equal(vm+g.scheduler_and_loading_cycles,g.cycles)
      }
    }
  }
  console.log('Two CPC deployments, ten transactions and 32 rejected controls verified.')
} else {
  console.log('Two independent deployments, four transactions and twelve rejected controls verified.')
}
JS
