#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
: "${CELLC:?provide the absolute path of cellc built at compiler.rev}"
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
git -C "$repo" archive "$(cat "$here/fixtures.rev")" research/authoring-v16/source research/segment-coverage research/resolved-coverage | tar -xf - -C "$work"
review="$work/research/wallet-coverage"
mkdir "$review"
cp "$here"/{wire.mjs,check.mjs,owners.json} "$review/"
cd "$work/research/authoring-v16/source"
for mode in compiled independent; do
    elf="$work/$mode.elf"
    "$CELLC" src/message.cell --entry-action verify --target riscv64-elf --target-profile ckb --artifact-assurance "$mode" -o "$elf"
    if [[ $mode == independent ]]; then
        cmp "$work/compiled.elf" "$elf"
        "$CELLC" verify-artifact "$elf"
    fi
    "$CELLC" gen-builder --target typescript --metadata "$elf.meta.json" -o "$work/$mode"
    (cd "$review" && node --experimental-strip-types check.mjs "$work/$mode")
done
