#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
lab=research/signing-stages
work=$root/target/stages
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
extract cellscript "${CELLSCRIPT_REPO:-https://github.com/CellScript-Labs/CellScript.git}" "$(cat "$lab/compiler.rev")"
extract ckb-sdk-rust "${CKB_SDK_REPO:-https://github.com/nervosnetwork/ckb-sdk-rust.git}" "$(cat "$lab/sdk.rev")"
extract fiber "${FIBER_REPO:-https://github.com/nervosnetwork/fiber-scripts.git}" "$(cat "$lab/fiber.rev")"
cd "$temp"
export CARGO_TARGET_DIR="$work/cargo" AUTH_BIN="$temp/auth"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked --manifest-path "$lab/Cargo.toml" --example cellc --bin cobuild-signing-stages
for id in a b; do
    export RUN_DIR="$temp/$id"
    mkdir "$RUN_DIR"
    if [[ ${1:-} == --fresh ]]; then
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages"
        cp "$RUN_DIR/receipt.json" "$work/fresh-$id.json"
    else
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages" "$root/$lab/$id.json"
        cmp "$RUN_DIR/receipt.json" "$root/$lab/$id.json"
    fi
    for mode in developer architect; do
        (
            cd "$RUN_DIR/bundle/$mode-sdk"
            cp "$root/$lab/check.mjs" .
            node --experimental-strip-types check.mjs
        )
    done
done
node --input-type=module <<'JS'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const [a,b] = ['a','b'].map(id => JSON.parse(readFileSync(id+'/receipt.json')))
assert.equal(a.elf,b.elf)
assert.notEqual(a.deployment.tx_hash,b.deployment.tx_hash)
assert.equal(new Set([...a.owners,...b.owners].map(x=>Buffer.from(x).subarray(0,20).toString('hex'))).size,6)
JS
echo "Two independent deployments, four transactions and twelve rejected controls verified."
