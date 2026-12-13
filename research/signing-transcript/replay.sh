#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab="$PWD/research/signing-transcript"
pin=$(cat "$lab/compiler.rev")
unset GTP_REVIEW GTP_OPTIMIZED
case ${1:-} in
    --optimized) pin=$(cat "$lab/optimized.rev")
        export GTP_REVIEW=1 GTP_OPTIMIZED=1 ;;
    --review) pin=$(cat research/signing-stages/cpc/compiler.rev)
        export GTP_REVIEW=1 ;;
    --record|"") ;;
    *) exit 2 ;;
esac
[[ $pin =~ ^[0-9a-f]{40}$ ]]
work="$PWD/target/transcript/$pin"
mkdir -p "$work"
export GTP_TRANSCRIPT_INPUTS="$work/inputs.json" GTP_TRANSCRIPT_OUTPUT="$work"
./scripts/prepare.sh
cargo test --locked --manifest-path node/Cargo.toml --test signing_coverage \
    compare_ten_projects -- --ignored --exact | tee "$work/input.log"
grep -Fq 'test result: ok. 1 passed;' "$work/input.log"
extract() {
    local name=$1 remote=$2 revision=$3
    [[ -d "$work/$name.git" ]] || git init --quiet --bare "$work/$name.git"
    if ! git -C "$work/$name.git" cat-file -e "$revision^{commit}" 2>/dev/null; then
        git -C "$work/$name.git" fetch --quiet --no-tags --depth 1 "$remote" "$revision"
    fi
    mkdir "$run/$name"
    git -C "$work/$name.git" archive "$revision" | tar -xf - -C "$run/$name"
}
run=$(mktemp -d "$work/run.XXXXXXXX")
trap 'find "$run" -depth -delete' EXIT
extract cellscript "${CELLSCRIPT_REPO:-https://github.com/CellScript-Labs/CellScript.git}" "$pin"
extract ckb-sdk-rust "${CKB_SDK_REPO:-https://github.com/nervosnetwork/ckb-sdk-rust.git}" "$(cat research/mixed-bundle/sdk.rev)"
cp "$lab/replay.rs" "$run/cellscript/tests/transcript_replay.rs"
cp "$lab/replay.mjs" "$work/"
cp docs/signing-vectors.json "$work/"
cd "$run/cellscript"
cargo test --locked --target-dir "$work/cargo" -p cellscript --test transcript_replay \
    replay -- --exact --nocapture | tee "$work/result.log"
grep -Fq 'test result: ok. 1 passed;' "$work/result.log"
if [[ ${1:-} == --review ]]; then
    node "$lab/review.mjs" "$work/measurements.json" "$lab/measurements.json"
elif [[ ${1:-} == --optimized ]]; then
    node "$lab/optimized.mjs" "$work/measurements.json" "$lab/review.json"
    cmp "$lab/optimized.json" "$work/measurements.json"
elif [[ ${1:-} == --record ]]; then
    cp "$work/measurements.json" "$lab/measurements.json"
else
    cmp "$lab/measurements.json" "$work/measurements.json"
fi
