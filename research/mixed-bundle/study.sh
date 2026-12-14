#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# The historical studies compare a signed deployment against specific source and metadata.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
lab=research/mixed-bundle
mkdir -p target
work=$(mktemp -d "$root/target/recipe.XXXXXXXX")
echo "Replaying the archived deployment in $work"
git archive "$(cat "$lab/translation.rev")" | tar -x -C "$work"
cd "$work"
mkdir .deps
for part in cobuild ckb zig zig-0.14.1.tar.xz; do
    if [[ -e "$root/.deps/$part" ]]; then ln -s "$root/.deps/$part" ".deps/$part"; fi
done
pin=$(cat compiler.rev)
if git -C "$root/.deps/cellscript" cat-file -e "$pin^{commit}" 2>/dev/null; then
    git clone -q --shared --no-checkout "$root/.deps/cellscript" .deps/cellscript
    git -C .deps/cellscript checkout -q --detach "$pin"
fi
unset CARGO_TARGET_DIR
build_reference() {
    ./scripts/reference.sh
    cargo run --locked
    for entry in native stream; do
        cargo run --locked --example cellc -- gen-builder --metadata "target/artifacts/$entry.elf.meta.json" --target typescript -o "target/$entry-sdk"
    done
}
case "${1:-}" in
    --node) exec ./scripts/node.sh --stream-reviewed ;;
    --stream|--policy-node)
        build_reference
        "$lab/stream/replay.sh"
        "$lab/policy/replay.sh"
        "$lab/policy/helpers.sh"
        if [[ $1 == --policy-node ]]; then "$lab/policy/replay.sh" --fresh; fi
        ;;
    --bundle)
        build_reference
        "$lab/replay.sh" "$2" "$3"
        ;;
    *) echo 'Use --node, --stream, --policy-node or --bundle COMPILER SDK' >&2; exit 2 ;;
esac
