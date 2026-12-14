#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Rebuild both sources with one compiler, in temporary package roots.
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript Git checkout}")
sdk=$(realpath "${2:?provide the ckb-sdk-rust Git checkout}")
[[ $# == 2 ]]
cache=$(realpath -m "${CPC_CACHE:-$repo/target/wire-widths-v17}")
mkdir -p "$cache"
work=$(mktemp -d "$cache/widths.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
control=$(cat "$lab/control.rev")
revision=$(cat "$lab/compiler.rev")
git -C "$repo" archive "$control" research/branch-review/policy research/signing-stages/sdk.rev | tar -x -C "$work"
mkdir "$work/ckb-sdk-rust" "$work/CellScript"
git -C "$sdk" archive "$(cat "$work/research/signing-stages/sdk.rev")" | tar -x -C "$work/ckb-sdk-rust"
git -C "$compiler" archive "$revision" | tar -x -C "$work/CellScript"
export CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-$cache/cli}")
(cd "$work/CellScript" && cargo build --locked -p cellscript --bin cellc)
cli="$CARGO_TARGET_DIR/debug/cellc"
base="$work/research/branch-review/policy"
mkdir -p "$work/typed/src"
cp "$base/Cell.toml" "$work/typed/"
cp "$lab/policy.cell" "$work/typed/src/main.cell"
(cd "$work/typed" && "$cli" lock)
for mode in compiled independent; do
    for source in control typed; do
        package=$base
        if [[ $source == typed ]]; then package="$work/typed"; fi
        out="$work/$source-$mode.elf"
        (cd "$package" && "$cli" . --entry-action verify --target riscv64-elf --target-profile ckb \
            --artifact-assurance "$mode" -o "$out")
        "$cli" verify-artifact "$out" --expect-target-profile ckb --deny-fail-closed --verify-sources --artifact-assurance "$mode"
        sha256sum "$out"
    done
    cmp "$work/control-$mode.elf" "$work/typed-$mode.elf"
done
cmp "$work/typed-compiled.elf" "$work/typed-independent.elf"
receipts="$repo/research/verifier-exits-v17"
cmp "$lab/compiler.rev" "$receipts/compiler.rev"
(cd "$receipts" && sha256sum --check --quiet receipts.sha256)
node --input-type=module - "$work/typed-independent.elf" "$revision" "$receipts" <<'JS'
import { strict as assert } from 'node:assert'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const [file, revision, receipts] = process.argv.slice(2)
const elf = readFileSync(file)
const digest = createHash('sha256').update(elf).digest('hex')
for (const deployment of ['a', 'b']) {
  const report = JSON.parse(readFileSync(receipts + '/' + deployment + '.json', 'utf8'))
  assert.equal(report.compiler, revision)
  for (const step of ['initialize', 'exercise', 'rotate', 'hybrid', 'migrate']) {
    const image = report[step].groups[1].images[0]
    assert.equal(image.sha256, digest, deployment + '/' + step)
    assert.equal(image.elf_bytes, elf.length)
  }
}
console.log('Matched ten recorded CPC Type images at SHA-256 ' + digest)
JS
printf 'Identical CPC guest bytes for control %s and the wire reader on compiler %s.\n' "$control" "$revision"
