#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
mkdir -p "$repo/target"
temp=$(mktemp -d "$repo/target/typed-cpc.XXXXXXXX")
trap 'rm -r -- "$temp"' EXIT
export CPC_CACHE=${CPC_CACHE:-"$repo/target/typed-cpc-cache"}
git clone --quiet --shared --no-checkout "$repo" "$temp"
git -C "$temp" checkout --quiet "$(cat "$here/fixtures.rev")" -- research/framed-cpc node/ckb.rev
lab="$temp/research/framed-cpc"
cp "$here/compiler.rev" "$lab/"
cat "$here/sites.patch" >>"$lab/driver.patch"
if [[ ${1:-} == --fresh ]]; then
    ln -s "$repo/.deps" "$temp/.deps"
else
    cp "$here"/{a.json,b.json,receipts.sha256} "$lab/"
fi
"$lab/replay.sh" "$@"
