#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript Git checkout}")
sdk=$(realpath "${2:?provide a ckb-sdk-rust Git checkout}")
[[ $# == 2 || ( $# == 3 && $3 == --fresh ) ]] || exit 2
export CPC_CACHE
CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/verifier-cost-v17}")
mkdir -p "$CPC_CACHE"
trial=$(mktemp -d "$CPC_CACHE/cost.XXXXXXXX")
trap 'rm -r -- "$trial"' EXIT

# Keep the historical driver's compiler and receipts intact in the source tree.
git clone -q --no-local --no-checkout "$repo" "$trial/project"
cd "$trial/project"
driver=research/verifier-exits-v17
git checkout -q "$(cat "$lab/driver.rev")" -- "$driver"
ln -s "$repo/.deps" .deps
cp "$lab/compiler.rev" "$driver/"
if [[ $# == 2 ]]; then
    (cd "$lab" && sha256sum --check receipts.sha256)
    evidence="$lab"
    mode=$evidence
else
    mode=--fresh
fi
"$driver/replay.sh" "$compiler" "$sdk" "$mode" | tee "$trial/run.log"
if [[ $mode == --fresh ]]; then
    evidence=$(sed -n 's/^New evidence in //p' "$trial/run.log")
    [[ -d "$evidence" && "$evidence" == "$CPC_CACHE/"* ]]
fi
node "$lab/cost.mjs" "$evidence" > "$trial/cost.json"
if [[ $mode == --fresh ]]; then
    cp "$trial/cost.json" "$evidence/cost.json"
else
    cmp "$lab/cost.json" "$trial/cost.json"
fi
cat "$trial/cost.json"
