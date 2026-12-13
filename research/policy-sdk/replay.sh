#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript checkout}")
sdk=$(realpath "${2:?provide the CKB Rust SDK checkout}")
case "${3:-}" in
    '') [[ $# == 2 ]] ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned node}" ;;
    *) exit 2 ;;
esac
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/policy-sdk}")
mkdir -p "$CPC_CACHE"
tmp=$(mktemp -d "$CPC_CACHE/policy.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
git clone -q --shared --no-checkout "$repo" "$tmp/repo"
cd "$tmp/repo"
git checkout -q "$(cat "$here/driver.rev")" -- research/{checkpoint-review,explicit-fields}
ln -s "$repo/.deps" .deps
lab=research/checkpoint-review
cp "$here/compiler.rev" "$lab/compiler.rev"
if [[ $# == 2 ]]; then
    (cd "$here" && sha256sum -c receipts.sha256)
    cp "$here/"{a,b}*.json "$here/receipts.sha256" "$lab/"
fi

# Use only the driver's source edits for explicit fields. Each receipt
# already contains v7 fields, including the original compiler identity.
sed -n '/^cat >> .*driver.patch.*PATCH/,/^PATCH$/{ /^cat >> /d; /^PATCH$/d; p; }' \
    research/explicit-fields/replay.sh > "$tmp/fields.patch"
grep -qF 'SealField::Lock {}' "$tmp/fields.patch"
cat "$tmp/fields.patch" "$here/replay.patch" >> "$lab/driver.patch"
export CPC_REVIEW="$here/review.mjs"
"$lab/replay.sh" "$compiler" "$sdk" "${@:3}"
