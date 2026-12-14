#!/usr/bin/env bash
# Build the two independently pinned studies. No sibling worktree is used.
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/reference.sh
cargo run --locked
./scripts/prepare.sh --spore
mkdir -p .deps/cellscript-spore/.deps
if [[ ! .deps/zig-0.14.1.tar.xz -ef .deps/cellscript-spore/.deps/zig-0.14.1.tar.xz ]]; then
  cp .deps/zig-0.14.1.tar.xz .deps/cellscript-spore/.deps/
fi
cd .deps/cellscript-spore
./scripts/reference.sh
cargo run --locked
