#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../../.." && pwd)
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/cpc-session-v4}")
mkdir -p "$CPC_CACHE"
stage=$(mktemp -d "$CPC_CACHE/replay.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/../driver.rev")" research/bound-builder | tar -x -C "$stage"
# The historical driver checks out a second pinned tree from its own Git
# repository. Keep the recorded rev files but use this study's receipts.
git clone --quiet --shared --no-checkout "$repo" "$stage/history"
mv "$stage/history/.git" "$stage/.git"
rmdir "$stage/history"
ln -s "$repo/.deps" "$stage/.deps"
cd "$stage/research/bound-builder"
cp "$lab/../compiler.rev" .
if [[ ${1:-} != --fresh ]]; then
    cp "$lab"/{e.json,f.json,receipts.sha256} .
fi
./replay.sh "$@"
