#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout}")
sdk=$(realpath "${2:?provide the CKB Rust SDK checkout}")
[[ $# == 2 ]]
export CPC_CACHE=$(realpath -m "${CPC_CACHE:-$repo/target/explicit-fields}")
mkdir -p "$CPC_CACHE"
tmp=$(mktemp -d "$CPC_CACHE/fields.XXXXXXXX")
trap 'rm -r -- "$tmp"' EXIT
git clone -q --shared --no-checkout "$repo" "$tmp/repo"
cd "$tmp/repo"
git checkout -q "$(cat "$here/driver.rev")" -- research/checkpoint-review
lab=research/checkpoint-review
(cd "$lab" && sha256sum -c receipts.sha256)
prior=$(cat "$lab/compiler.rev")
current=$(cat "$here/compiler.rev")
git -C "$compiler" cat-file -e "$current^{commit}"
# The signed receipts keep all fields except the compiler label.
# The extension plans also require the explicit field in every writer record.
for trial in a b; do
    file="$lab/$trial.json"
    test "$(grep -cF "\"compiler\": \"$prior\"" "$file")" = 1
    sed -i "s/\"compiler\": \"$prior\"/\"compiler\": \"$current\"/" "$file"
    plans="$lab/$trial-extension.json"
    test "$(grep -cF '"seal": {' "$plans")" = 10
    sed -i '/        "seal": {/a\          "field": {\n            "kind": "lock"\n          },' "$plans"
done
cp "$here/compiler.rev" "$lab/compiler.rev"
(cd "$lab" && sha256sum {a,b}*.json >receipts.sha256)
cat >> "$lab/driver.patch" <<'PATCH'
--- a/research/branch-review/replay.sh
+++ b/research/branch-review/replay.sh
@@ -57,0 +58,2 @@
+sed -i 's/Seal { slot:/Seal { field: cellscript_ckb_adapter::signing::SealField::Lock {}, slot:/g' "$src/src"/{session,cpc}.rs
+grep -qF 'SealField::Lock {}' "$src/src/cpc.rs"
--- a/research/branch-review/selection.mjs
+++ b/research/branch-review/selection.mjs
@@ -76 +76 @@
-        assert.deepEqual(w.seal, {slot:0,offset:0,placeholder:65,minimum:65,maximum:65})
+        assert.deepEqual(w.seal, {field:{kind:'lock'},slot:0,offset:0,placeholder:65,minimum:65,maximum:65})
@@ -82 +82 @@
-      assert.deepEqual(w.seal, {slot:1,offset,placeholder:width,minimum:width===96?96:45,maximum:width})
+      assert.deepEqual(w.seal, {field:{kind:'lock'},slot:1,offset,placeholder:width,minimum:width===96?96:45,maximum:width})
@@ -125,0 +126,2 @@
+  p => { delete p.writers[1].seal.field },
+  p => { p.writers[4].seal.field.kind = 'raw' },
@@ -140 +142 @@
-console.log('Rejected eight jointly altered reviews and a missing dispatch in both modes')
+console.log('Rejected ten jointly altered reviews and a missing dispatch in both modes')
PATCH
"$lab/replay.sh" "$compiler" "$sdk"
