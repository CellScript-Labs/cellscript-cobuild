#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout}")
sdk=$(realpath "${2:?provide the pinned CKB SDK checkout}")
[[ $# == 3 ]] || { echo "Expected --fresh or a saved evidence directory" >&2; exit 2; }
export CPC_EVENTS="$lab"
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/verifier-exits-v17}")
mkdir -p "$CPC_CACHE"
trial=$(mktemp -d "$CPC_CACHE/process.XXXXXXXX")
trap 'rm -r -- "$trial"' EXIT
args=()
if [[ $3 == --fresh ]]; then
    : "${CKB_BIN:?provide the pinned local integration node}"
    args=(--fresh)
else
    export CPC_ARCHIVE=$(realpath "$3")
    evidence=$CPC_ARCHIVE
fi
git clone -q --shared --no-checkout "$repo" "$trial/project"
cd "$trial/project"
driver=research/wallet-v17
prior=research/ordered-reads-v17
git checkout -q "$(cat "$lab/driver.rev")" -- "$driver" "$prior"
ln -s "$repo/.deps" .deps
cp "$lab/compiler.rev" "$driver/"
cat "$lab/driver.patch" >> "$driver/profiles.patch"
cat "$lab/schedule.patch" >> "$driver/review.patch"
if [[ $3 != --fresh ]]; then
    for id in a b; do
        cp "$evidence/$id"{,-calls,-checkpoints,-execution,-extension,-preflight,-signed,-wallet,-stages,-resize}.json "$driver/"
    done
    (cd "$driver" && sha256sum {a,b}*.json >receipts.sha256)
fi
"$driver/replay.sh" "$compiler" "$sdk" "${args[@]}" | tee "$trial/run.log"
if [[ $3 == --fresh ]]; then
    evidence=$(sed -n 's/^New evidence in //p' "$trial/run.log")
    [[ -d "$evidence" && "$evidence" == "$CPC_CACHE/"* ]]
fi
# The original comparison reads the target compiler revision beside itself.
cp "$prior/compare.mjs" "$lab/compiler.rev" "$trial/"
node "$trial/compare.mjs" "$prior" "$evidence"
node "$lab/check.mjs" "$evidence"
