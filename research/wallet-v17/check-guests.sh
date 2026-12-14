#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript Git checkout}")
sdk=$(realpath "${2:?provide the ckb-sdk-rust Git checkout}")
cache=$(realpath -m "${CPC_CACHE:-$repo/target/wallet-v17}")
mkdir -p "$cache"
work=$(mktemp -d "$cache/guests.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" research/branch-review/policy research/signing-stages/sdk.rev | tar -x -C "$work"
mkdir "$work/ckb-sdk-rust"
git -C "$sdk" archive "$(cat "$work/research/signing-stages/sdk.rev")" | tar -x -C "$work/ckb-sdk-rust"
export CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-$cache/cli}")
cli="$CARGO_TARGET_DIR/debug/cellc"
for rev in first compiler; do
    mkdir "$work/$rev"
    git -C "$compiler" archive "$(cat "$lab/$rev.rev")" | tar -x -C "$work/$rev"
    (cd "$work/$rev" && cargo build --locked -p cellscript --bin cellc)
    for mode in compiled independent; do
        out="$work/$rev-$mode.elf"
        (cd "$work/research/branch-review/policy" && "$cli" . --entry-action verify --target riscv64-elf \
            --target-profile ckb --artifact-assurance "$mode" -o "$out")
        "$cli" verify-artifact "$out" --expect-target-profile ckb --deny-fail-closed --verify-sources --artifact-assurance "$mode"
        node "$lab/compare.mjs" --guest "$out"
    done
    cmp "$work/$rev-compiled.elf" "$work/$rev-independent.elf"
done
cmp "$work/first-independent.elf" "$work/compiler-independent.elf"
