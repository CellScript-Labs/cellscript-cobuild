#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../../.."
lab=research/mixed-bundle/policy
pin=$(cat research/mixed-bundle/stream/compiler.rev)
cli="$PWD/target/stream-tools-$pin/cargo/debug/examples/cellc"
if [[ ! -x $cli ]]; then
  ./research/mixed-bundle/stream/replay.sh --build-only
fi
for profile in policy policy-index; do
  dir=target/$profile
  mkdir -p "$dir/src"
  cp "$lab/Cell.toml" "$dir/"
  if [[ $profile == policy ]]; then
    cp "$lab/Cell.lock" "$dir/"
    cp "$lab/actions.cell" "$dir/src/main.cell"
  else
    cp "$lab/index.lock" "$dir/Cell.lock"
    sed 's/witness length:/witness last_index:/g;s/== length as u64/== (last_index as u64) + 1/g' \
      "$lab/actions.cell" >"$dir/src/main.cell"
  fi
  (
    cd "$dir"
    "$cli" build --frozen --artifact stream-policy --artifact-assurance independent --target riscv64-elf
    "$cli" gen-builder --metadata build/main.elf.meta.json --target typescript -o sdk
  )
done
node "$lab/identity.mjs" >target/identity.json
cmp "$lab/identities.json" target/identity.json
unset POLICY_RUN
verify() {
  cargo test --locked --manifest-path node/Cargo.toml --bin cobuild-signed-replay \
    placement::stream::policy::replay::reviewed -- --ignored --exact --nocapture | tee target/policy-test.log
  grep -Fq 'test result: ok. 1 passed;' target/policy-test.log
}
verify
if [[ ${1:-} == --fresh ]]; then
  ./scripts/prepare.sh --node
  export CKB_BIN="${CKB_BIN:?supply a local executable matching node/ckb.rev}"
  RUN_DIR=$(mktemp -d "$PWD/target/policy-net.XXXXXXXX")
  export RUN_DIR
  cargo run --locked --manifest-path node/Cargo.toml -- --policy
  export POLICY_RUN="$RUN_DIR"
  verify
  printf 'Fresh signed receipts and group measurements in %s\n' "$RUN_DIR"
fi
