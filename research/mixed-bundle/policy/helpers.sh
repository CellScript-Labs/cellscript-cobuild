#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Reproduce E2101 without changing the signed experiment.
set -euo pipefail
cd "$(dirname "$0")/../../.."
lab=research/mixed-bundle/policy
cli="$PWD/target/stream-tools-$(cat research/mixed-bundle/stream/compiler.rev)/cargo/debug/examples/cellc"
for name in shared outside small; do
  dir="target/policy-$name"
  mkdir -p "$dir/src"
  cp "$lab/Cell.toml" "$dir/"
  file="$dir/src/main.cell"
  if [[ $name == small ]]; then
    sed '/^module /a private fn count_ok(inputs: u64) -> bool { return witness::count() == inputs + 1; }
      s/require witness::count() == inputs + 1;/require count_ok(inputs);/' "$lab/actions.cell" >"$file"
  else
    git show "$(cat research/mixed-bundle/translation.rev):src/stream.cell" | sed '/^public action verify/,$d' >"$file"
    cat >>"$file" <<'CELL'
public action mint(witness length: u32) {
    let inputs = ckb::cell_count(source::input(0));
    require witness::size(source::input(inputs)) == length as u64;
    require check_material(1, inputs);
}
public action burn(witness length: u32) {
    let inputs = ckb::cell_count(source::input(0));
    require witness::size(source::input(inputs)) == length as u64;
    require check_material(2, inputs);
}
CELL
    if [[ $name == outside ]]; then
      sed -i '/if !(witness::count()/d
        /let inputs = ckb::cell_count/a\    require witness::count() == inputs + 1;
      ' "$file"
    fi
  fi
  if [[ ${1:-} == --sources-only ]]; then continue; fi
  (
    cd "$dir"
    "$cli" lock
    if "$cli" build --frozen --artifact stream-policy --artifact-assurance independent --target riscv64-elf >build.log 2>&1; then
      [[ $name != shared ]]
      wc -c build/main.elf
    else
      [[ $name == shared ]]
      grep -F "[E2101] Type group entry: callee 'check_material' uses an operation outside the bounded caller-value policy body" build.log
    fi
  )
done
