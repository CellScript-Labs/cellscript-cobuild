#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout}")
sdk=$(realpath "${2:?provide a CKB SDK checkout}")
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/checkpoint-review}")
case "${3:-}" in
    '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned CKB executable}" ;;
    --guests) [[ $# == 3 ]] ;;
    *) exit 2 ;;
esac
mkdir -p "$CPC_CACHE"
tmp=$(mktemp -d "$CPC_CACHE/review.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
git clone -q --shared --no-checkout "$repo" "$tmp/repo"
cd "$tmp/repo"
git checkout -q "$(cat "$lab/driver.rev")" -- research/extension-review
prior=research/extension-review
git checkout -q "$(cat "$prior/driver.rev")" -- research/resolved-wallet
driver=research/resolved-wallet
base=research/branch-review
git checkout -q "$(cat "$driver/harness.rev")" -- "$base"
ln -s "$repo/.deps" .deps
cp "$lab/compiler.rev" "$base/compiler.rev"
if [[ ${3:-} == --guests ]]; then
    "$base/check-guests.sh" "$compiler" "$sdk"
    exit
fi
cp "$driver/wallet.patch" "$prior/rotation.patch" "$prior/selection.mjs" "$lab/checkpoints.patch" "$base/"
cp "$lab/check.mjs" "$base/checkpoints.mjs"
git apply --unidiff-zero --whitespace=error-all "$driver/replay.patch"
git apply --unidiff-zero --whitespace=error-all "$prior/driver.patch"
git apply --unidiff-zero --whitespace=error-all "$lab/driver.patch"
if [[ ${3:-} == --fresh ]]; then
    "$base/replay.sh" "$compiler" "$sdk" --fresh
else
    cp "$lab/"*.json "$base/"
    (cd "$base" && sha256sum {a,b}{,-calls,-execution,-preflight,-signed}.json >receipts.sha256)
    "$base/replay.sh" "$compiler" "$sdk"
fi
