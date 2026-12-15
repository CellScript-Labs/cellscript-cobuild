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
target=riscv64imac-unknown-none-elf
cargo +1.71.1 build --locked --release --target "$target" \
  -p transaction-cobuild-type-demo -p transaction-cobuild-lock-demo -p transaction-cobuild-otx-lock-demo
mkdir -p "$root/target"
for name in type lock otx-lock; do
  cp "target/$target/release/transaction-cobuild-$name-demo" "$root/target/$name.elf"
done
cp "$root/target/type.elf" "$root/target/upstream.elf"
cd "$root"
sha256sum --check scripts/references.sha256
./scripts/transcript-auth.sh
