#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript Git checkout}")
sdk=$(realpath "${2:?provide the ckb-sdk-rust Git checkout}")
case "${3:-}" in
    '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned local integration node}" ;;
    *) exit 2 ;;
esac
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/wallet-v17}")
mkdir -p "$CPC_CACHE"
trial=$(mktemp -d "$CPC_CACHE/wallet.XXXXXXXX")
trap 'rm -r -- "$trial"' EXIT
driver=research/wallet-signing
revision=$(cat "$lab/driver.rev")
git clone -q --shared --no-checkout "$repo" "$trial/project"
cd "$trial/project"
git checkout -q "$revision" -- "$driver"
mkdir "$trial/reference"
cp "$driver"/{a,b}.json "$trial/reference/"
ln -s "$repo/.deps" .deps
cp "$lab/compiler.rev" "$lab/deployment.patch" "$driver/"
cat "$lab/profiles.patch" >> "$driver/harness.patch"
git apply --whitespace=error-all "$lab/review.patch"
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
