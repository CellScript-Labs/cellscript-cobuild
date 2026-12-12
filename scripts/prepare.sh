#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

checkout() {
  local path=$1 repository=$2 revision=$3
  if [[ ! -e "$path" ]]; then
    local temp
    temp=$(mktemp -d "$path.XXXXXXXX")
    git -C "$temp" init -q
    git -C "$temp" fetch -q --no-tags --depth 1 "$repository" "$revision"
    git -C "$temp" checkout -q --detach FETCH_HEAD
    mv -T "$temp" "$path"
  fi
  [[ "$(git -C "$path" rev-parse HEAD)" == "$revision" && -z "$(git -C "$path" status --porcelain)" ]] ||
    { echo "Unexpected revision or local changes in $path" >&2; exit 1; }
}
mkdir -p .deps
checkout .deps/cellscript https://github.com/CellScript-Labs/CellScript.git "$(cat compiler.rev)"
checkout .deps/cobuild https://github.com/cryptape/ckb-transaction-cobuild-poc.git "$(cat upstream.rev)"
if [[ ${1:-} == --spore ]]; then
  checkout .deps/cellscript-spore https://github.com/CellScript-Labs/cellscript-spore.git "$(cat spore.rev)"
  cmp compiler.rev .deps/cellscript-spore/compiler.rev
fi
if [[ ${1:-} == --node ]]; then
  checkout .deps/ckb https://github.com/nervosnetwork/ckb.git "$(cat node/ckb.rev)"
fi
