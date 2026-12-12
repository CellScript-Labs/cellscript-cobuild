#!/usr/bin/env bash
# Run the upstream harness twice without modifying its assertions or build tree.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
./scripts/reference.sh
cargo run --locked
unset CARGO_TARGET_DIR
tmp=$(mktemp -d "$root/target/upstream.XXXXXXXX")
printf 'Upstream logs in %s\n' "$tmp"
cd .deps/cobuild/tests
cargo +1.97.1 test --locked --lib --no-run --message-format=json >"$tmp/build.jsonl"
bin=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="tests" and .executable!=null)|.executable' "$tmp/build.jsonl")
test -x "$bin"
cd "$tmp"
mkdir -p build/release
cp "$root"/.deps/cobuild/build/{auth,secp256k1_data_20210801} build/
for entry in lock otx-lock; do
  cp "$root/target/$entry.elf" "build/release/transaction-cobuild-$entry-demo"
done
for phase in original cellscript; do
  file="$root/target/upstream.elf"
  if [[ $phase == cellscript ]]; then file="$root/target/artifacts/message.elf"; fi
  cp "$file" build/release/transaction-cobuild-type-demo
  CAPSULE_TEST_ENV=release "$bin" --test-threads=1 | tee "$phase.log"
  grep -Fq 'test result: ok. 5 passed; 0 failed; 0 ignored;' "$phase.log"
  grep -Fq 'test tests::test_type_script ... ok' "$phase.log"
done
