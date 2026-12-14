#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript clone}")
sdk=$(realpath "${2:?provide the CKB SDK clone}")
case "${3:-}" in
    '') [[ $# == 2 ]]; (cd "$here" && sha256sum -c receipts.sha256) ;;
    --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned CKB executable}" ;;
    *) exit 2 ;;
esac
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/wallet-signing}")
mkdir -p "$CPC_CACHE"
tmp=$(mktemp -d "$CPC_CACHE/sign.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
git clone -q --shared --no-checkout "$repo" "$tmp/repo"
cd "$tmp/repo"
lab=research/policy-sdk
git checkout -q "$(cat "$here/driver.rev")" -- "$lab"
ln -s "$repo/.deps" .deps
cp "$here/compiler.rev" "$lab/"
export CPC_STAGE_DIR="$tmp"
export CPC_WALLET="$here/wallet.mjs" CPC_SIGNING="$here"
export CPC_VERIFY="$CPC_CACHE/verifier/debug/verify-cpc-response"
CARGO_TARGET_DIR="$CPC_CACHE/verifier" cargo build --locked --manifest-path "$here/verifier/Cargo.toml"
cp "$here/harness.patch" "$lab/replay.patch"
if [[ $# == 2 ]]; then
    cp "$here/"{a,b}*.json "$lab/"
    (cd "$lab" && sha256sum {a,b}{,-calls,-checkpoints,-execution,-extension,-preflight,-signed,-wallet}.json >receipts.sha256)
fi
"$lab/replay.sh" "$compiler" "$sdk" "${@:3}" | tee "$tmp/replay.log"
if [[ $# == 2 ]]; then
    node "$here/review-proofs.mjs" "$here"
    for name in {a,b}-{stages,resize}.json; do cmp "$here/$name" "$tmp/$name"; done
else
    out=$(sed -n 's/^New evidence in //p' "$tmp/replay.log")
    [[ -d "$out" && "$out" == "$CPC_CACHE/"* ]]
    node "$here/review-proofs.mjs" "$out"
    cp "$tmp/"{a,b}-{stages,resize}.json "$out/"
fi
