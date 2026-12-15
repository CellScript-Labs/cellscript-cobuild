#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a CellScript checkout}")
sdk=$(realpath "${2:?provide the CKB SDK checkout}")
args=()
case "${3:-}" in
  '') [[ $# == 2 ]] ;;
  --archive) [[ $# == 3 ]] ;;
  --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned integration binary}"; args=(--fresh) ;;
  *) exit 2 ;;
esac
export MIXED_CACHE READ_RESULTS READ_STUDY="$lab" READ_PROJECT="$repo"
MIXED_CACHE=$(realpath -m "${MIXED_CACHE:-$repo/target/mixed-reads-v17}")
mkdir -p "$MIXED_CACHE"
READ_RESULTS=$(mktemp -d "$MIXED_CACHE/observed.XXXXXXXX")
work=$(mktemp -d "$MIXED_CACHE/check.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
cd "$work"
prior=research/mixed-signing-v17
git -C "$repo" archive "$(cat "$lab/driver.rev")" "$prior" | tar -xf -
(cd "$prior" && sha256sum --check receipts.sha256)
if [[ $# == 2 ]]; then
  (cd "$lab/receipts" && sha256sum --check receipts.sha256)
  cp "$lab"/receipts/{*.json,receipts.sha256} "$prior/"
  cp "$lab/receipts/reads.jsonl" "$prior/"
fi
cp "$lab/compiler.rev" "$prior/"
patch --batch --fuzz=0 -p1 < "$lab/driver.patch"
"$prior/replay.sh" "$compiler" "$sdk" "${args[@]}" | tee "$work/run.log"
if [[ ${3:-} == --fresh ]]; then
  receipts=$(sed -n 's/^Fresh receipts //p' "$work/run.log")
  [[ -d "$receipts" && "$receipts" == "$MIXED_CACHE/"* ]]
  cp "$receipts/"*.json "$READ_RESULTS/"
  (cd "$READ_RESULTS" && sha256sum *.json reads.jsonl >receipts.sha256)
elif [[ ${3:-} == --archive ]]; then
  (cd "$READ_RESULTS" && sha256sum --check "$lab/archive.sha256")
else
  for name in reads.jsonl summary.json; do cmp "$lab/receipts/$name" "$READ_RESULTS/$name"; done
fi
printf 'Observed in %s\n' "$READ_RESULTS"
