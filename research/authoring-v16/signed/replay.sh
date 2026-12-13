#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../../.." && pwd)
export CPC_CACHE=${CPC_CACHE:-"$repo/target/authoring-v16-signing"}
mkdir -p "$CPC_CACHE"
stage=$(mktemp -d "$CPC_CACHE/driver.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -x -C "$stage"
cd "$stage"
cp "$lab/compiler.rev" research/signing-transcript/optimized.rev
study=research/signing-stages/cpc
cp -R "$lab/../source/$study/." "$study/"
case "${1:-}" in
  --fresh)
    : "${CKB_BIN:?use the absolute path to the pinned CKB integration binary}"
    ln -s "$repo/.deps" .deps
    test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)" ;;
  '')
    (cd "$lab" && sha256sum --check receipts.sha256)
    cp "$lab"/{e,f}.json "$study/" ;;
  *) exit 2 ;;
esac
mkdir -p target
ln -s "$CPC_CACHE" target/cpc
# The selected driver assigns e and f to the two measurements in this study.
sed 's/ids=(a b c d e f)/ids=(e f)/' research/signing-stages/replay.sh > research/signing-stages/selected.sh
bash research/signing-stages/selected.sh --cpc "$@"
