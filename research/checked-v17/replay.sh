#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript checkout}")
sdk=$(realpath "${2:?provide the pinned CKB Rust SDK checkout}")
case "${3:-}" in
    '') [[ $# == 2 ]] ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned integration binary}" ;;
    *) exit 2 ;;
esac
(cd "$lab" && sha256sum -c receipts.sha256)
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/ordered-reads-v17}")
mkdir -p "$CPC_CACHE"
trial=$(mktemp -d "$CPC_CACHE/reads.XXXXXXXX")
trap 'rm -r -- "$trial"' EXIT
# The pinned observers create further local clones. Start a new object
# store here so the replay also works in a shared checkout.
git clone -q --no-local --no-checkout "$repo" "$trial/project"
cd "$trial/project"
: "${CELLC:?provide cellc from compiler.rev}"
mkdir "$trial/application"
git archive "$(cat "$lab/translation.rev")" | tar -xf - -C "$trial/application"
node "$lab/check.mjs" "$CELLC" "$trial/application" "$trial/compiled"
node "$lab/compare.mjs" --guest "$trial/compiled/research_branch-review_policy-verify.elf"
driver=research/verifier-exits-v17
git checkout -q "$(cat "$lab/driver.rev")" -- "$driver"
ln -s "$repo/.deps" .deps
cmp "$lab/compiler.rev" "$driver/compiler.rev"
(cd "$driver" && sha256sum -c receipts.sha256)
observed="$PWD/$driver"
"$driver/replay.sh" "$compiler" "$sdk" "${3:-$observed}" | tee "$trial/run.log"
if [[ $# == 3 ]]; then
    observed=$(sed -n 's/^New evidence in //p' "$trial/run.log")
    [[ -d "$observed" && "$observed" == "$CPC_CACHE/"* ]]
fi
node "$lab/compare.mjs" "$lab" "$observed"
