#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
export CPC_CACHE=${CPC_CACHE:-"$repo/target/bound-builder"}
mkdir -p "$CPC_CACHE"
stage=$(mktemp -d "$CPC_CACHE/driver.XXXXXXXX")
parent=$(mktemp -d "$CPC_CACHE/parent.XXXXXXXX")
trap 'rm -r -- "$stage" "$parent"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -x -C "$parent"
git -C "$repo" archive "$(cat "$parent/research/dual-sdk/driver.rev")" | tar -x -C "$stage"
cd "$stage"
patch --batch --fuzz=0 -p1 < "$parent/research/session-v3/driver.patch"
patch --batch --fuzz=0 -p1 < "$parent/research/typed-arguments/site.patch"
patch --batch --fuzz=0 -p1 < "$lab/binding.patch"
cp "$lab/compiler.rev" research/signing-transcript/optimized.rev
study=research/signing-stages/cpc
cp -R "$stage/research/authoring-v16/source/$study/." "$study/"
case "${1:-}" in
  --fresh)
    : "${CKB_BIN:?use the absolute path to the pinned CKB integration binary}"
    ln -s "$repo/.deps" .deps
    test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)" ;;
  ''|--reference)
    (cd research/paired-spans/cpc && sha256sum --check receipts.sha256)
    cp research/paired-spans/cpc/compiler.rev "$study/reframed.rev"
    cp research/paired-spans/cpc/e.json "$study/c.json"
    cp research/paired-spans/cpc/f.json "$study/d.json"
    if [[ $# == 0 ]]; then
      (cd "$lab" && sha256sum --check receipts.sha256)
      cp "$lab"/{e,f}.json "$study/"
    fi ;;
  *) exit 2 ;;
esac
mkdir -p target
ln -s "$CPC_CACHE" target/cpc
# Offline replay keeps the four pinned deployments in their own slots.
ids="c d e f"
if [[ ${1:-} == --reference ]]; then
  ids="c d"
  shift
fi
sed "s/ids=(a b c d e f)/ids=($ids)/" research/signing-stages/replay.sh > research/signing-stages/selected.sh
bash research/signing-stages/selected.sh --cpc "$@"
