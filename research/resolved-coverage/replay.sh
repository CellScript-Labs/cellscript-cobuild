#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?pass the CellScript checkout}")
sdk=$(realpath "${2:?pass the ckb-sdk-rust checkout}")
base=$(realpath -m "${COVERAGE_CACHE:-$repo/target/resolved-coverage}")
mkdir -p "$base"
stage=$(mktemp -d "$base/driver.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -x -C "$stage"
cd "$stage"
ln -s "$repo/.deps" .deps
./scripts/prepare.sh --node
./scripts/reference.sh
patch --batch --fuzz=0 -p1 < "$lab/driver.patch"
cp "$lab/coverage.rs" research/mixed-bundle/src/
cp "$lab/check-entries.mjs" research/mixed-bundle/
cp research/authoring-v16/source/src/{native,extra,message}.cell src/
mkdir -p target/mixed-deps/{cellscript,ckb-sdk-rust}
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -x -C target/mixed-deps/cellscript
git -C "$sdk" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -x -C target/mixed-deps/ckb-sdk-rust
export CARGO_TARGET_DIR="$base/sdk"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
builder="$CARGO_TARGET_DIR/debug/cobuild-mixed-bundle"
cargo build --locked --manifest-path research/mixed-bundle/Cargo.toml --example cellc
cargo build --locked --manifest-path research/mixed-bundle/Cargo.toml
"$builder" build
"$SDK_CLI" gen-builder --metadata target/artifacts/native.elf.meta.json --target typescript -o target/native-sdk
export CARGO_TARGET_DIR="$base/nodetarget"
export RUN_DIR="$stage/target/replay"
mkdir -p "$RUN_DIR"
case "${3:-}" in
  --fresh)
    : "${CKB_BIN:?set CKB_BIN to the pinned CKB integration binary}"
    cargo run --locked --manifest-path node/Cargo.toml -- --mixed ;;
  '') cp "$lab/mixed.json" "$RUN_DIR/" ;;
  *) exit 2 ;;
esac
cargo test --locked --manifest-path node/Cargo.toml placement::mixed::replay::fresh -- --ignored --exact | tee "$RUN_DIR/replay.log"
grep -Fq 'test result: ok. 1 passed; 0 failed;' "$RUN_DIR/replay.log"
cp "$RUN_DIR"/{mixed,mixed-groups}.json docs/
"$builder"
node research/mixed-bundle/check-entries.mjs
if [[ ${3:-} == --fresh ]]; then
  output=$(mktemp -d "$base/receipts.XXXXXXXX")
  cp docs/{mixed,mixed-groups}.json target/mixed-review/{evidence,*-coverage,*-bindings}.json "$output/"
  printf 'Fresh receipts %s\n' "$output"
else
  cmp "$lab/mixed-groups.json" "$RUN_DIR/mixed-groups.json"
  for file in evidence mint-coverage burn-coverage reversed-coverage; do
    cmp "$lab/$file.json" "target/mixed-review/$file.json"
  done
  echo "Both materializations, five signer messages and all VM results reproduced."
fi
