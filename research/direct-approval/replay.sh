#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
cache=$(realpath -m "${APPROVAL_CACHE:-$repo/target/direct-approval}")
mkdir -p "$cache"
export AUTH_BIN="$cache/guest/riscv64imac-unknown-none-elf/release/direct-verifier"
CARGO_TARGET_DIR="$cache/guest" cargo build --release --locked --target riscv64imac-unknown-none-elf --manifest-path "$lab/verifier/Cargo.toml"
work=$(mktemp -d "$cache/study.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" research/signing-stages node scripts compiler.rev upstream.rev | tar -xf - -C "$work"
cd "$work"
ln -s "$repo/.deps" .deps
mkdir -p target
ln -s "$cache" target/stages
patch --batch --fuzz=0 -p1 < "$lab/driver.patch"
study=research/signing-stages
cp -R "$lab"/{check.mjs,compiler.rev,approval} "$study/"
case ${1:-} in
  --fresh) [[ $# == 1 ]] ;;
  "") (cd "$lab" && sha256sum -c receipts.sha256)
      cp "$lab"/{a,b}.json "$study/" ;;
  *) exit 2 ;;
esac
bash "$study/replay.sh" "$@"
