#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../../.."
lab=research/mixed-bundle
trial="$lab/stream"
revision="$trial/compiler.rev"
if [[ ${1:-} == --retained-tools ]]; then revision="$lab/policy/retained/compiler.rev"; fi
pin=$(cat "$revision")
[[ "$pin" =~ ^[0-9a-f]{40}$ ]]
build="$PWD/target/stream-tools-$pin"
stage="$build/$lab"
mkdir -p "$stage"
fetch() {
  local dir=$1 repo=$2 revision=$3
  [[ -d "$dir" ]] || git init -q --bare "$dir"
  if ! git -C "$dir" cat-file -e "$revision^{commit}" 2>/dev/null; then
    git -C "$dir" fetch --depth 1 --no-tags "$repo" "$revision"
  fi
}
fetch "$build/compiler.git" "${CELLSCRIPT_REPO:-https://github.com/CellScript-Labs/CellScript.git}" "$pin"
fetch "$build/sdk.git" "${CKB_SDK_REPO:-https://github.com/nervosnetwork/ckb-sdk-rust.git}" "$(cat "$lab/sdk.rev")"
cp "$lab"/{Cargo.toml,Cargo.lock,sdk.rev,prepare.sh} "$stage/"
cp "$revision" "$stage/"
cp -R "$lab/src" "$lab/examples" "$stage/"
"$stage/prepare.sh" "$build/compiler.git" "$build/sdk.git"
if [[ ${1:-} == --retained-tools ]]; then
  cargo build --locked --manifest-path "$stage/Cargo.toml" --target-dir "$build/cargo" --example cellc
  exit 0
fi
cargo build --locked --manifest-path "$stage/Cargo.toml" --target-dir "$build/cargo" --bins --examples
export SDK_CLI="$build/cargo/debug/examples/cellc"
tool="$build/cargo/debug/cobuild-mixed-bundle"
"$tool" stream-build
if [[ ${1:-} == --build-only ]]; then exit 0; fi
"$tool" stream
for profile in native extra; do
  cmp "$trial/$profile.json" "target/stream-$profile-review/evidence.json"
done
cargo test --locked --manifest-path node/Cargo.toml placement::stream::replay::reviewed -- --ignored --exact --nocapture | tee target/stream-reviewed.log
grep -Fq 'test result: ok. 1 passed;' target/stream-reviewed.log
node "$trial/check.mjs" >target/stream-proofs.json
cmp "$trial/proofs.json" target/stream-proofs.json
