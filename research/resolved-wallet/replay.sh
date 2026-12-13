#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript checkout}")
sdk=$(realpath "${2:?provide the pinned CKB SDK checkout}")
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/resolved-wallet}")
case "${3:-}" in
    '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the local integration node}" ;;
    --guests) [[ $# == 3 ]] ;;
    *) exit 2 ;;
esac
mkdir -p "$CPC_CACHE"
tmp=$(mktemp -d "$CPC_CACHE/session.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
git clone -q --shared --no-checkout "$repo" "$tmp/repo"
cd "$tmp/repo"
git checkout -q "$(cat "$lab/harness.rev")" -- research/branch-review
ln -s "$repo/.deps" .deps
base=research/branch-review
cp "$lab/compiler.rev" "$base/compiler.rev"
if [[ ${3:-} == --guests ]]; then
    "$base/check-guests.sh" "$compiler" "$sdk"
    exit
fi
cp "$lab/wallet.patch" "$base/"
git apply --unidiff-zero --whitespace=error-all "$lab/replay.patch"
if [[ ${3:-} == --fresh ]]; then
    "$base/replay.sh" "$compiler" "$sdk" --fresh
else
    cp "$lab/"*.json "$base/"
    (cd "$base"; sha256sum {a,b}{,-calls,-execution,-preflight,-signed}.json >receipts.sha256)
    "$base/replay.sh" "$compiler" "$sdk"
fi
