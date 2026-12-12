#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
archive=.deps/zig-0.14.1.tar.xz
if [[ ! -f "$archive" ]]; then
  curl --fail --silent --show-error --location --retry 3 --output "$archive.part" \
    https://ziglang.org/download/0.14.1/zig-x86_64-linux-0.14.1.tar.xz
  mv "$archive.part" "$archive"
fi
echo "24aeeec8af16c381934a6cd7d95c807a8cb2cf7df9fa40d359aa884195c4716c  $archive" | sha256sum -c -
if [[ ! -x .deps/zig/zig ]]; then
  tmp=$(mktemp -d .deps/zig.XXXXXXXX)
  tar -xJf "$archive" --strip-components=1 -C "$tmp"
  mv -T "$tmp" .deps/zig
fi
[[ "$(.deps/zig/zig version)" == 0.14.1 ]]
