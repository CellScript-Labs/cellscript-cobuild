#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../../../.."
root=$PWD
lab=research/mixed-bundle/policy
trial="$root/$lab/retained"
pin=$(cat "$trial/compiler.rev")
node "$trial/wire.mjs"
./scripts/prepare.sh
if [[ ${1:-} == --fresh ]]; then
  ./scripts/prepare.sh --node
  export CKB_BIN="${CKB_BIN:?supply a local executable matching node/ckb.rev}"
fi
./research/mixed-bundle/stream/replay.sh --retained-tools
cli="$root/target/stream-tools-$pin/cargo/debug/examples/cellc"
"./$lab/helpers.sh" --sources-only
study=$(mktemp -d "$root/target/retained.XXXXXXXX")
mkdir -p "$study/$lab" "$study/node"
cp -R node/{Cargo.toml,Cargo.lock,ckb.rev,src} "$study/node/"
cp "$lab"/{bind,encode}.mjs "$study/$lab/"
ln -s "$root/.deps" "$study/.deps"
ln -s "$root/docs" "$study/docs"
cd "$study"
export CARGO_TARGET_DIR="$study/host"
verify() {
  export POLICY_RUN="$1"
  cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
    placement::stream::policy::replay::reviewed -- --ignored --exact --nocapture | tee "$1/review.log"
  grep -Fq 'test result: ok. 1 passed;' "$1/review.log"
}
for arm in inline shared outside; do
  archive="$trial/$arm"
  source="$root/target/policy-$arm/src/main.cell"
  if [[ $arm == inline ]]; then
    archive="$root/$lab"
    source="$archive/actions.cell"
  fi
  mkdir -p target/policy/src "$arm"
  cp "$root/$lab/Cell.toml" "$archive/Cell.lock" target/policy/
  cp "$source" target/policy/src/main.cell
  cp "$archive/identities.json" "$lab/"
  (
    cd target/policy
    "$cli" build --frozen --artifact stream-policy --artifact-assurance independent --target riscv64-elf
    "$cli" gen-builder --metadata build/main.elf.meta.json --target typescript -o sdk
  )
  node "$trial/check.mjs" "$arm" "$archive"
  cp "$archive/policy.json" "$arm/"
  verify "$study/$arm"
  cmp "$archive/groups.json" "$arm/groups.json"
  baseline="$trial/overlap/$arm"
  mkdir "$arm/signed"
  cp "$baseline/policy.json" "$arm/signed/"
  POLICY_OVERLAP="$arm" verify "$study/$arm/signed"
  cmp "$baseline/groups.json" "$arm/signed/groups.json"
  cmp "$baseline/overlap.json" "$arm/signed/overlap.json"
  node "$trial/check.mjs" "$arm" "$archive" "$study/$arm/signed"
  if [[ ${1:-} == --fresh ]]; then
    export RUN_DIR="$study/$arm/live"
    mkdir -p "$RUN_DIR"
    POLICY_OVERLAP="$arm" cargo run --locked --manifest-path node/Cargo.toml -- --policy
    POLICY_OVERLAP="$arm" verify "$RUN_DIR"
    node "$trial/check.mjs" "$arm" "$archive" "$RUN_DIR"
    cmp "$baseline/overlap.json" "$RUN_DIR/overlap.json"
    echo "New signed evidence in $RUN_DIR"
  fi
  mv target/policy "target/$arm"
done
