#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript Git checkout}")
sdk=$(realpath "${2:?provide the CKB Rust SDK checkout}")
cache=$(realpath -m "${CPC_CACHE:-"$repo/target/branch-review"}")
case "${3:-}" in
    '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?set the path to the pinned local node}" ;;
    *) exit 2 ;;
esac
mkdir -p "$cache"
tmp=$(mktemp -d "$cache/run.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
mkdir -p "$tmp"/{driver,base,tree}
git -C "$repo" archive "$(cat "$lab/harness.rev")" research/execution-review | tar -x -C "$tmp"
observer="$tmp/research/execution-review"
git -C "$repo" archive "$(cat "$observer/observer.rev")" research/checked-dispatch | tar -x -C "$tmp"
previous="$tmp/research/checked-dispatch"
git -C "$repo" archive "$(cat "$previous/driver.rev")" research/executed-cpc | tar -x -C "$tmp"
prior="$tmp/research/executed-cpc"
git -C "$repo" archive "$(cat "$previous/base.rev")" research/preflight-cpc | tar -x -C "$tmp"
base="$tmp/research/preflight-cpc"
cmp "$previous/driver.rev" "$base/driver.rev"
git -C "$repo" archive "$(cat "$prior/fixtures.rev")" research/framed-cpc research/typed-cpc | tar -x -C "$tmp"
here="$tmp/research/framed-cpc"
git -C "$repo" archive "$(cat "$here/driver.rev")" research/bound-builder | tar -x -C "$tmp/driver"
driver="$tmp/driver/research/bound-builder"
git -C "$repo" archive "$(cat "$driver/driver.rev")" | tar -x -C "$tmp/base"
git -C "$repo" archive "$(cat "$tmp/base/research/dual-sdk/driver.rev")" | tar -x -C "$tmp/tree"
cd "$tmp/tree"
for delta in "$tmp/base/research/session-v3/driver.patch" "$tmp/base/research/typed-arguments/site.patch" \
    "$driver/binding.patch" "$here/driver.patch" "$tmp/research/typed-cpc/sites.patch"; do
    patch --batch --fuzz=0 -p1 <"$delta"
done
src=research/signing-stages
if [[ ${3:-} == --fresh ]]; then
    ln -s "$repo/.deps" .deps
    test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
fi
cp -R "$lab"/policy/{Cell.lock,Cell.toml,src} "$src/cpc/"
cp "$lab/compiler.rev" "$src/cpc/optimized.rev"
mkdir -p target/stages/{cellscript,ckb-sdk-rust} "$src/src/groups"
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -x -C target/stages/cellscript
git -C "$sdk" archive "$(cat "$src/sdk.rev")" | tar -x -C target/stages/ckb-sdk-rust
cp "$prior/watch.rs" "$src/src/groups/"
git apply --whitespace=error-all --unidiff-zero "$prior/watch.patch"
cp "$previous/review.rs" "$src/src/cpc/preflight.rs"
git apply --whitespace=error-all --unidiff-zero "$base/dispatch.patch"
git apply --whitespace=error-all "$previous/sdk.patch"
git apply --whitespace=error-all "$observer/observe.patch"
git apply --whitespace=error-all "$lab/callers.patch"
CARGO_TARGET_DIR="$cache/guest" cargo build --locked --release --target riscv64imac-unknown-none-elf --manifest-path "$here/verifier/Cargo.toml"
export AUTH_BIN="$cache/guest/riscv64imac-unknown-none-elf/release/cpc-verifier"
export CARGO_TARGET_DIR="$cache/cargo" SDK_CLI="$cache/cargo/debug/examples/cellc"
cargo build --locked --features cpc --manifest-path "$src/Cargo.toml" --example cellc --bin cobuild-signing-stages
fresh=${3:-}
check_trial() (
    local id=$1
    export RUN_DIR="$tmp/$id"
    mkdir "$RUN_DIR"
    if [[ $fresh == --fresh ]]; then
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages"
    else
        "$CARGO_TARGET_DIR/debug/cobuild-signing-stages" "$lab/$id.json"
        cmp "$RUN_DIR/receipt.json" "$lab/$id.json"
        cmp "$RUN_DIR/preflight.json" "$lab/$id-preflight.json"
        cmp "$RUN_DIR/observed.json" "$lab/$id-calls.json"
        cmp "$RUN_DIR/signed.json" "$lab/$id-signed.json"
        cmp "$RUN_DIR/execution.json" "$lab/$id-execution.json"
    fi
    for mode in developer architect; do
        cp "$src/cpc/check.mjs" "$RUN_DIR/bundle/$mode-sdk/"
        (cd "$RUN_DIR/bundle/$mode-sdk" && node --experimental-strip-types check.mjs)
    done
    node "$prior/check.mjs" "$RUN_DIR"
    node "$base/check.mjs" "$RUN_DIR"
    node "$previous/check.mjs" "$RUN_DIR"
    node "$lab/check.mjs" "$RUN_DIR" "$observer/$id.json" "$lab/compiler.rev"
)
if [[ $fresh == --fresh ]]; then
    check_trial a
    check_trial b
else
    check_trial a &
    first=$!
    check_trial b &
    second=$!
    status=0
    wait "$first" || status=1
    wait "$second" || status=1
    ((status == 0))
fi
node "$here/check.mjs" "$tmp/a/receipt.json" "$tmp/b/receipt.json"
if [[ ${3:-} == --fresh ]]; then
    evidence=$(mktemp -d "$cache/observed.XXXXXXXX")
    for id in a b; do
        cp "$tmp/$id/receipt.json" "$evidence/$id.json"
        cp "$tmp/$id/preflight.json" "$evidence/$id-preflight.json"
        cp "$tmp/$id/observed.json" "$evidence/$id-calls.json"
        cp "$tmp/$id/signed.json" "$evidence/$id-signed.json"
        cp "$tmp/$id/execution.json" "$evidence/$id-execution.json"
    done
    echo "New evidence in $evidence"
fi
