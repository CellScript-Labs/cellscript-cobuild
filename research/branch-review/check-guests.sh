#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Both sources have a zero-byte budget for changes across compiler revisions.
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript Git checkout}")
sdk=$(realpath "${2:?provide the CKB Rust SDK checkout}")
cache=$(realpath -m "${CPC_CACHE:-$repo/target/branch-review}")
mkdir -p "$cache"
tmp=$(mktemp -d "$cache/guests.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
mkdir -p "$tmp/ckb-sdk-rust" "$tmp/old" "$tmp/new"
git -C "$repo" archive "$(cat "$lab/harness.rev")" research/execution-review research/signing-stages/sdk.rev | tar -x -C "$tmp"
git -C "$repo" archive "$(cat "$lab/control.rev")" research/framed-cpc/policy | tar -x -C "$tmp"
git -C "$sdk" archive "$(cat "$tmp/research/signing-stages/sdk.rev")" | tar -x -C "$tmp/ckb-sdk-rust"
export CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-$cache/native}")
for pin in old new; do
    if [[ $pin == old ]]; then
        rev=$(cat "$tmp/research/execution-review/compiler.rev")
    else
        rev=$(cat "$lab/compiler.rev")
    fi
    git -C "$compiler" archive "$rev" | tar -x -C "$tmp/$pin"
    (cd "$tmp/$pin" && cargo build --locked -p cellscript --bin cellc)
    cli="$CARGO_TARGET_DIR/debug/cellc"
    for source in control branch; do
        if [[ $source == control ]]; then
            dir="$tmp/research/framed-cpc/policy"
        else
            dir="$lab/policy"
        fi
        for mode in compiled independent; do
            out="$tmp/$pin-$source-$mode.elf"
            (cd "$dir" && "$cli" . --entry-action verify --target riscv64-elf --target-profile ckb --artifact-assurance "$mode" -o "$out")
            if [[ $mode == independent ]]; then
                "$cli" verify-artifact "$out"
                cmp "$tmp/$pin-$source-compiled.elf" "$out"
            fi
        done
    done
done
for source in control branch; do
    cmp "$tmp/old-$source-independent.elf" "$tmp/new-$source-independent.elf"
done
(cd "$tmp" && sha256sum -c "$lab/guests.sha256")
