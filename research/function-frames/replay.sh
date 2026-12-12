#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
lab="$root/research/function-frames"
compiler=$(realpath "${1:?supply an independent compiler checkout with the study revisions}")
node "$lab/check.mjs"
source_rev=$(cat "$lab/source.rev")
git cat-file -e "$source_rev^{commit}"
./scripts/reference.sh
mkdir -p target
base=$(mktemp -d "$root/target/function-frames.XXXXXXXX")
echo "Temporary results under $base"
for arm in before after control candidate; do
  rev=$(cat "$lab/$arm.rev")
  git -C "$compiler" cat-file -e "$rev^{commit}"
  dir="$base/$arm"
  mkdir -p "$dir"/{target,.deps/cellscript}
  git archive "$source_rev" Cargo.toml Cargo.lock src tests docs rust-toolchain.toml | tar xf - -C "$dir"
  git -C "$compiler" archive "$rev" | tar xf - -C "$dir/.deps/cellscript"
  (
    cd "$dir"
    export CARGO_TARGET_DIR="$dir/target"
    cp "$root/target/upstream.elf" target/
    head -n1 "$root/scripts/references.sha256" | sha256sum -c -
    git init -q
    git apply --unidiff-zero "$lab/review.patch"
    case "$arm" in
      before|after) git -C "$root" show "$source_rev:Cargo.lock" >Cargo.lock ;;
      control) cp "docs/development-040/messages.json" "docs/messages.json" ;;
      candidate) cp "$lab/messages.json" "docs/messages.json" ;;
    esac
    cargo run --locked
    node "$lab/check.mjs" "$arm" "$dir/target/artifacts/message.elf"
    if [[ "$arm" == control || "$arm" == candidate ]]; then
      for trial in 1 2; do
        cargo test --locked --test replay messages::message_first_replay -- --exact --test-threads=1 | tee "trial-$trial.log"
        grep -Fq 'test result: ok. 1 passed;' "trial-$trial.log"
        cmp "target/messages.json" "docs/messages.json"
      done
    fi
  )
done
