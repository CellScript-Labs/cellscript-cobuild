#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the compiler Git checkout}")
sdk=$(realpath "${2:?provide the CKB SDK Git checkout}")
args=()
case "${3:-}" in
  '') [[ $# == 2 ]] ;;
  --archive) [[ $# == 3 ]] ;;
  --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the integration node}"; args=(--fresh) ;;
  *) exit 2 ;;
esac
export SEGMENT_CACHE GUEST_STUDY="$lab" GUEST_PROJECT="$repo"
SEGMENT_CACHE=$(realpath -m "${SEGMENT_CACHE:-$repo/target/guest-reads-v17}")
mkdir -p "$SEGMENT_CACHE"
work=$(mktemp -d "$SEGMENT_CACHE/review.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
cd "$work"
prior=research/segment-approval-v17
git -C "$repo" archive "$(cat "$lab/driver.rev")" "$prior" | tar -xf -
(cd "$prior" && sha256sum --check receipts.sha256)
if [[ $# == 2 ]]; then
  (cd "$lab/receipts" && sha256sum --check receipts.sha256)
  cp "$lab"/receipts/{signed.json,coverage.jsonl,dispatch.jsonl,receipts.sha256} "$prior/"
fi
cp "$lab/compiler.rev" "$prior/"
patch --batch --fuzz=0 -p1 < "$lab/driver.patch"
"$prior/replay.sh" "$compiler" "$sdk" "${args[@]}" | tee "$work/run.log"
if [[ ${3:-} == --fresh ]]; then
  result=$(sed -n 's/^New evidence in //p' "$work/run.log")
  [[ -d "$result" && "$result" == "$SEGMENT_CACHE/"* ]]
  (cd "$result" && sha256sum reads.jsonl summary.json >observations.sha256)
else
  result=$(sed -n 's/^Replay in //p' "$work/run.log")
  [[ -d "$result" && "$result" == "$SEGMENT_CACHE/"* ]]
  if [[ $# == 2 ]]; then
    (cd "$lab/receipts" && sha256sum --check observations.sha256)
    for file in reads.jsonl summary.json; do cmp "$lab/receipts/$file" "$result/$file"; done
  else
    (cd "$result" && sha256sum --check "$lab/archive.sha256")
  fi
fi
