#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/reference.sh
cargo run --locked
cargo run --locked --example cellc -- gen-builder --metadata target/artifacts/native.elf.meta.json --target typescript -o target/native-sdk
cargo run --locked --example cellc -- gen-builder --metadata target/artifacts/stream.elf.meta.json --target typescript -o target/stream-sdk
cargo test --locked --tests -- --test-threads=1
cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1 | tee target/receipt-tests.log
grep -Fq 'test result: ok. 11 passed; 0 failed;' target/receipt-tests.log
