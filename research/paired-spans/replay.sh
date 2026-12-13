#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?pass the CellScript checkout}")
sdk=$(realpath "${2:?pass the ckb-sdk-rust checkout}")
base=$(realpath -m "${SPAN_CACHE:-$repo/target/paired-spans}")
mkdir -p "$base"
stage=$(mktemp -d "$base/corpus.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/driver.rev")" | tar -x -C "$stage"
cd "$stage"
ln -s "$repo/.deps" .deps
./scripts/prepare.sh
export GTP_TRANSCRIPT_OUTPUT="$stage"
export GTP_TRANSCRIPT_INPUTS="$stage/inputs.json"
export GTP_OPTIMIZED=1 GTP_REVIEW=1
export CARGO_TARGET_DIR="$base/node"
cargo test --locked --manifest-path node/Cargo.toml --test signing_coverage compare_ten_projects -- --ignored --exact | tee input.log
grep -Fq 'test result: ok. 1 passed;' input.log
cp research/signing-transcript/replay.mjs docs/signing-vectors.json .
mkdir ckb-sdk-rust
git -C "$sdk" archive "$(cat research/mixed-bundle/sdk.rev)" | tar -x -C ckb-sdk-rust
for revision in before compiler; do
  export CARGO_TARGET_DIR="$base/$revision-target"
  mkdir "$revision"
  git -C "$compiler" archive "$(cat "$lab/$revision.rev")" | tar -x -C "$revision"
  for variant in expanded paired; do
    label=$variant
    if [[ $revision == before ]]; then
      [[ $variant == paired ]] || continue
      label=before
    fi
    file="$revision/tests/transcript_replay.rs"
    cp research/signing-transcript/replay.rs "$file"
    patch --batch --fuzz=0 "$file" < "$lab/$variant.patch"
    rm -f measurements.json
    (cd "$revision" && cargo test --locked -p cellscript --test transcript_replay replay -- --exact --nocapture) | tee "$label.log"
    grep -Fq 'test result: ok. 1 passed;' "$label.log"
    mv measurements.json "$label.json"
    cmp "$lab/$label.json" "$label.json"
  done
done
node "$lab/compare.mjs" "$stage"
