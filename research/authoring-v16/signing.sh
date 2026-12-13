#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=${SOURCE_REPO:-$(cd "$lab/../.." && pwd)}
work=${CPC_CACHE:-"$repo/target/authoring-v16-signing"}
mkdir -p "$work"
stage=$(mktemp -d "${TMPDIR:-/tmp}/cpc-authoring.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
mkdir -p target
ln -s "$work" target/cpc
cp "$lab/compiler.rev" research/signing-transcript/optimized.rev
study=research/signing-stages/cpc
cp -R "$lab/source/$study/." "$study/"
cp "$lab"/{e,f}.json "$study/"
# This epoch has exactly two receipts. The other four belong to older
# compilers and are still replayed by the original, unmodified root lab.
sed 's/ids=(a b c d e f)/ids=(e f)/' research/signing-stages/replay.sh > research/signing-stages/selected.sh
bash research/signing-stages/selected.sh --cpc "$@"
