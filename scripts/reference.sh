#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
./scripts/prepare.sh
./scripts/zig.sh
cd .deps/cobuild
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
export TARGET_CC="$root/scripts/riscv-clang" TARGET_AR=llvm-ar
unset CARGO_TARGET_DIR
name=transaction-cobuild-type-demo
cargo +1.71.1 build --locked --release --target riscv64imac-unknown-none-elf -p "$name"
mkdir -p "$root/target"
cp "target/riscv64imac-unknown-none-elf/release/$name" "$root/target/upstream.elf"
sha256sum "$root/target/upstream.elf"
