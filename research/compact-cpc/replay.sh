#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
cache=$(realpath -m "${CPC_CACHE:-$repo/target/compact-cpc}")
mkdir -p "$cache"
scratch=$(mktemp -d "$cache/run.XXXXXXXX")
trap 'rm -r -- "$scratch"' EXIT
mkdir -p "$scratch"/{driver,base,tree}
git -C "$repo" archive "$(cat "$here/driver.rev")" research/bound-builder research/paired-spans/cpc/compiler.rev | tar -x -C "$scratch/driver"
driver="$scratch/driver/research/bound-builder"
git -C "$repo" archive "$(cat "$driver/driver.rev")" | tar -x -C "$scratch/base"
git -C "$repo" archive "$(cat "$scratch/base/research/dual-sdk/driver.rev")" | tar -x -C "$scratch/tree"
cd "$scratch/tree"
for delta in "$scratch/base/research/session-v3/driver.patch" "$scratch/base/research/typed-arguments/site.patch" "$driver/binding.patch" "$here/harness.patch"; do
    patch --batch --fuzz=0 -p1 < "$delta"
done
lab=research/signing-stages
cp "$here/cost.rs" "$lab/src/cpc/"
cp -R "research/authoring-v16/source/$lab/cpc" "$lab/control"
cp -R "$here/policy"/{Cell.lock,Cell.toml,src} "$lab/cpc/"
cp "$scratch/driver/research/paired-spans/cpc/compiler.rev" "$lab/cpc/reframed.rev"
cp "$here/compiler.rev" research/signing-transcript/optimized.rev
cp "$here/comparison.json" .
node "$here/check.mjs"
case ${1:-} in
    --fresh) [[ $# == 1 ]]
        ln -s "$repo/.deps" .deps
        test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)" ;;
    "") [[ $# == 0 ]]
        (cd "$here" && sha256sum -c receipts.sha256)
        cp "$here"/{e,f}.json "$lab/cpc/" ;;
    *) exit 2 ;;
esac
mkdir -p target
ln -s "$cache" target/cpc
bash "$lab/replay.sh" --cpc "$@"
