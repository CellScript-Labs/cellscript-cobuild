#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
pin=$(cat upstream.rev)
test "$(git -C .deps/cobuild rev-parse HEAD)" = "$pin"
test "$(.deps/zig/zig version)" = 0.14.1
mkdir -p target
dir=$(mktemp -d "$PWD/target/transcript.XXXXXXXX")
# Keep the path dependency inside the same Cargo workspace. Cargo 1.71
# otherwise includes its absolute path in crate identity and changes the ELF.
cp -r verifier/{Cargo.toml,Cargo.lock,src} "$dir/"
git -C .deps/cobuild archive "$pin" ckb-transaction-cobuild | tar -x -C "$dir"
export TARGET_CC="$PWD/scripts/riscv-clang" TARGET_AR=llvm-ar
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
unset CARGO_TARGET_DIR
target=riscv64imac-unknown-none-elf
cargo +1.71.1 build --locked --release --target "$target" --manifest-path "$dir/Cargo.toml"
cp "$dir/target/$target/release/transcript-auth" target/transcript-auth
echo "f67020e5a216652646bf6f6361509def793307123285ac4c3e7e01a07d7e8091  target/transcript-auth" | sha256sum --check
