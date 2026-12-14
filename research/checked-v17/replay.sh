#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript checkout}")
sdk=$(realpath "${2:?provide the pinned CKB Rust SDK checkout}")
case "${3:-}" in
    '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned integration binary}" ;;
    *) exit 2 ;;
esac
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/ordered-reads-v17}")
mkdir -p "$CPC_CACHE"
trial=$(mktemp -d "$CPC_CACHE/reads.XXXXXXXX")
trap 'rm -r -- "$trial"' EXIT
git clone -q --shared --no-checkout "$repo" "$trial/project"
cd "$trial/project"
: "${CELLC:?provide cellc from compiler.rev}"
mkdir "$trial/application"
git archive "$(cat "$lab/translation.rev")" | tar -xf - -C "$trial/application"
node "$lab/check.mjs" "$CELLC" "$trial/application" "$trial/compiled"
node "$lab/compare.mjs" --guest "$trial/compiled/research_branch-review_policy-verify.elf"
driver=research/wallet-v17
git checkout -q "$(cat "$lab/driver.rev")" -- "$driver"
ln -s "$repo/.deps" .deps
mkdir "$trial/reference"
cp "$driver"/{a,b}{,-execution}.json "$trial/reference/"
cp "$lab/compiler.rev" "$driver/"
if [[ $# == 2 ]]; then
    cp "$lab"/{a,b}*.json "$lab/receipts.sha256" "$driver/"
fi
"$driver/replay.sh" "$compiler" "$sdk" "${@:3}" | tee "$trial/run.log"
observed=$lab
if [[ $# == 3 ]]; then
    observed=$(sed -n 's/^New evidence in //p' "$trial/run.log")
    [[ -d "$observed" && "$observed" == "$CPC_CACHE/"* ]]
fi
node "$lab/compare.mjs" "$trial/reference" "$observed"
