#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
cache=$(realpath -m "${CPC_CACHE:-$repo/target/framed-cpc}")
case ${1:-} in
    --fresh) [[ $# == 1 ]]
        : "${CKB_BIN:?provide the integration binary}"
        test "$(git -C "$repo/.deps/ckb" rev-parse HEAD)" = "$(cat "$repo/node/ckb.rev")" ;;
    "") [[ $# == 0 ]]
        (cd "$here" && sha256sum -c receipts.sha256) ;;
    *) exit 2 ;;
esac
mkdir -p "$cache"
temp=$(mktemp -d "$cache/run.XXXXXXXX")
trap 'rm -r -- "$temp"' EXIT
mkdir -p "$temp"/{driver,base,tree}
git -C "$repo" archive "$(cat "$here/driver.rev")" research/bound-builder |tar -xf - -C "$temp/driver"
driver="$temp/driver/research/bound-builder"
git -C "$repo" archive "$(cat "$driver/driver.rev")" |tar -xf - -C "$temp/base"
git -C "$repo" archive "$(cat "$temp/base/research/dual-sdk/driver.rev")" |tar -xf - -C "$temp/tree"
cd "$temp/tree"
for delta in "$temp/base/research/session-v3/driver.patch" "$temp/base/research/typed-arguments/site.patch" "$driver/binding.patch"; do
    patch --batch --fuzz=0 -p1 < "$delta"
done
patch --batch --fuzz=0 -p1 < "$here/driver.patch"
lab=research/signing-stages
mkdir -p target/stages
if [[ ${1:-} == --fresh ]]; then ln -s "$repo/.deps" .deps; fi
cp -R "$here"/policy/{Cell.lock,Cell.toml,src} "$lab/cpc/"
cp "$here/compiler.rev" "$lab/cpc/optimized.rev"
extract() {
    local name=$1 remote=$2 revision=$3
    local mirror=$cache/$name.git
    [[ $revision =~ ^[0-9a-f]{40}$ ]]
    [[ -d "$mirror" ]] || git init --quiet --bare "$mirror"
    if ! git -C "$mirror" cat-file -e "$revision^{commit}" 2>/dev/null; then
        git -C "$mirror" fetch --quiet --no-tags --depth 1 "$remote" "$revision"
    fi
    mkdir "target/stages/$name"
    git -C "$mirror" archive "$revision" |tar -xf - -C "target/stages/$name"
}
extract cellscript "${CELLSCRIPT_REPO:-https://github.com/CellScript-Labs/CellScript.git}" "$(cat "$here/compiler.rev")"
extract ckb-sdk-rust "${CKB_SDK_REPO:-https://github.com/nervosnetwork/ckb-sdk-rust.git}" "$(cat "$lab/sdk.rev")"
CARGO_TARGET_DIR="$cache/guest" cargo build --locked --release --target riscv64imac-unknown-none-elf --manifest-path "$here/verifier/Cargo.toml"
export AUTH_BIN="$cache/guest/riscv64imac-unknown-none-elf/release/cpc-verifier"
export CARGO_TARGET_DIR="$cache/cargo"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked --features cpc --manifest-path "$lab/Cargo.toml" --example cellc --bin cobuild-signing-stages
for id in a b; do
    export RUN_DIR="$temp/$id"
    mkdir "$RUN_DIR"
    if [[ ${1:-} == --fresh ]]; then
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages"
        cp "$RUN_DIR/receipt.json" "$cache/fresh-$id.json"
    else
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages" "$here/$id.json"
        cmp "$RUN_DIR/receipt.json" "$here/$id.json"
    fi
    for mode in developer architect; do
        cp "$lab/cpc/check.mjs" "$RUN_DIR/bundle/$mode-sdk/"
        (cd "$RUN_DIR/bundle/$mode-sdk" && node --experimental-strip-types check.mjs)
    done
done
node "$here/check.mjs" "$temp/a/receipt.json" "$temp/b/receipt.json"
