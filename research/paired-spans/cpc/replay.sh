#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../../.." && pwd)
export CPC_CACHE=${CPC_CACHE:-"$repo/target/paired-spans-cpc"}
mkdir -p "$CPC_CACHE"
stage=$(mktemp -d "$CPC_CACHE/driver.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -x -C "$stage"
cd "$stage"
cp "$lab/compiler.rev" research/signing-transcript/optimized.rev
study=research/signing-stages/cpc
git -C "$repo" archive "$(cat "$lab/../driver.rev")" "research/authoring-v16/source/$study" research/authoring-v16/signed | tar -x -C "$stage"
cp -R "$stage/research/authoring-v16/source/$study/." "$study/"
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
if [[ $# == 0 ]]; then
  node --input-type=module - "$lab" "$stage" <<'JS'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const load = path => JSON.parse(readFileSync(path, 'utf8'))
const verdicts = r => Object.entries(r.controls).map(([name,c]) => [name,c.location,c.exit])
for (const id of ['e','f']) {
  const current = load(`${process.argv[2]}/${id}.json`)
  const previous = load(`${process.argv[3]}/research/authoring-v16/signed/${id}.json`)
  assert.deepEqual(verdicts(current), verdicts(previous))
  assert.equal(current.elf_bytes, previous.elf_bytes)
  assert.notEqual(current.elf, previous.elf)
  for (const step of ['initialize','migrate','hybrid','rotate','exercise']) {
    const parent = receipt => receipt[step].groups[1].images[0]
    assert.equal(parent(current).stack_bytes, parent(previous).stack_bytes)
  }
}
console.log('Both sets of first failures, parent ELF sizes and peak guest stacks agree.')
JS
fi
