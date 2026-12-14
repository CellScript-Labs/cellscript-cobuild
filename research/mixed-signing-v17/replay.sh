#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout}")
sdk=$(realpath "${2:?provide a ckb-sdk-rust checkout}")
case "${3:-}" in
  --fresh) [[ $# == 3 ]]; CKB_BIN=$(realpath "${CKB_BIN:?provide the pinned integration binary}"); export CKB_BIN ;;
  '') [[ $# == 2 ]]; (cd "$lab" && sha256sum -c receipts.sha256) ;;
  *) exit 2 ;;
esac
unset APPROVAL_PHASE LOCAL_RPC
cache=$(realpath -m "${MIXED_CACHE:-$repo/target/mixed-signing-v17}")
mkdir -p "$cache"
stage=$(mktemp -d "$cache/driver.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
cd "$stage"

# Unpack the existing experiment separately from this checkout. Neither
# the ordinary project pin nor the old signer code selects the new compiler.
base=$(cat "$lab/driver.rev")
mkdir pinned
git -C "$repo" archive "$base" research/resolved-coverage research/wallet-coverage/wire.mjs \
    research/checked-v17/{translation.rev,entries.json} | tar -xf - -C pinned
prior=pinned/research/resolved-coverage
git -C "$repo" archive "$(cat "$prior/driver.rev")" | tar -xf -
git -C "$repo" archive "$(cat pinned/research/checked-v17/translation.rev)" \
    src/{native,message,extra}.cell | tar -xf -
patch --batch --fuzz=0 -p1 < "$prior/driver.patch"
cp "$prior/coverage.rs" research/mixed-bundle/src/
cp "$prior/check-entries.mjs" pinned/research/wallet-coverage/wire.mjs research/mixed-bundle/
patch --batch --fuzz=0 -p1 < "$lab/signing.patch"
cp "$lab/session.rs" research/mixed-bundle/src/
cp "$lab/approval.rs" node/src/placement/mixed/
cp "$lab/wallet.mjs" research/mixed-bundle/
mkdir -p target/mixed-deps/{cellscript,ckb-sdk-rust} .deps
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -xf - -C target/mixed-deps/cellscript
git -C "$sdk" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -xf - -C target/mixed-deps/ckb-sdk-rust
ln -s "$stage/target/mixed-deps/cellscript" .deps/cellscript
for item in ckb cobuild; do
  ln -s "$repo/.deps/$item" ".deps/$item"
  [[ -z "$(git -C ".deps/$item" status --porcelain)" ]]
done
[[ "$(git -C .deps/ckb rev-parse HEAD)" == "$(cat node/ckb.rev)" ]]
[[ "$(git -C .deps/cobuild rev-parse HEAD)" == "$(cat upstream.rev)" ]]
cp "$repo/target/"{upstream,lock,otx-lock}.elf target/
sha256sum -c scripts/references.sha256

export CARGO_TARGET_DIR=${MIXED_BUILD_TARGET:-"$cache/builder"}
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
export MIXED_BUILDER="$CARGO_TARGET_DIR/debug/cobuild-mixed-bundle"
cargo build --locked --manifest-path research/mixed-bundle/Cargo.toml --example cellc
cargo build --locked --manifest-path research/mixed-bundle/Cargo.toml
"$MIXED_BUILDER" build
"$SDK_CLI" gen-builder --metadata target/artifacts/native.elf.meta.json --target typescript -o target/native-sdk
node --input-type=module <<'NODE'
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import assert from 'node:assert/strict'
const entries = JSON.parse(readFileSync('pinned/research/checked-v17/entries.json'))
for (const name of ['native', 'extra', 'message']) {
  const match = entries.filter(e => e.path === 'src/' + name + '.cell')
  assert.equal(match.length, 1)
  const elf = readFileSync('target/artifacts/' + name + '.elf')
  assert.equal(match[0].bytes, elf.length)
  assert.equal(match[0].elf, createHash('sha256').update(elf).digest('hex'))
}
NODE

export CARGO_TARGET_DIR=${MIXED_NODE_TARGET:-"$cache/node"}
export RUN_DIR="$stage/target/replay"
mkdir "$RUN_DIR"
if [[ ${3:-} == --fresh ]]; then
  cargo run --locked --manifest-path node/Cargo.toml -- --mixed
else
  cp "$lab"/{mixed,developer-*,architect-*}.json "$RUN_DIR/"
fi
cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
  placement::mixed::replay::fresh -- --ignored --exact | tee "$RUN_DIR/replay.log"
grep -Fq 'test result: ok. 1 passed; 0 failed;' "$RUN_DIR/replay.log"
cp "$RUN_DIR"/{mixed,mixed-groups}.json docs/
"$MIXED_BUILDER"
node research/mixed-bundle/check-entries.mjs
cp target/mixed-review/{evidence,*-coverage,*-bindings}.json "$RUN_DIR/"
node research/mixed-bundle/wallet.mjs replay
files=(mixed mixed-groups evidence {mint,burn,reversed}-coverage {developer,architect}-{preview,request,final})
if [[ ${3:-} == --fresh ]]; then
  output=$(mktemp -d "$cache/receipts.XXXXXXXX")
  for file in "${files[@]}"; do cp "$RUN_DIR/$file.json" "$output/"; done
  printf 'Fresh receipts %s\n' "$output"
else
  for file in "${files[@]}"; do cmp "$lab/$file.json" "$RUN_DIR/$file.json"; done
  echo 'Reproduced both wallet reviews, five signed messages and the recorded VM executions.'
fi
