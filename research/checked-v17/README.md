# Co-Build entries and CPC wallet replay

[CellScript 79fe860d](https://github.com/CellScript-Labs/CellScript/commit/79fe860d2e20c35b7e73a71800fe5347e59f8f39) built
[seven entries](entries.json) from the [application snapshot](https://github.com/CellScript-Labs/cellscript-cobuild/tree/5b0f200d6c816e83f8c612d138623e56ce4d3c0d).
Compiled and independent admission reproduced identical executable bytes,
effects, ordered proof records and runtime access inventories. Each mode
verified 178 proof records. The generated TypeScript builders passed 70
tests in each mode, with 14 conditional skips.

## Signed policy execution

The [first](a.json) and [second](b.json) local deployments both used
the checked 24,448-byte policy. Each committed initialization, migration,
hybrid authorization, rotation and exercise. Each rejected 21 Type
changes and one stale wallet signature at the expected program, location
and exit. Both modes reconstructed the rotation requests, retained the
first three proofs and requested a replacement fourth proof and final
wallet signature. Replay checked 32 proofs and 96 changes to proof
identity, digest or length.

The host observer checked ordered transaction reads and 196 calls
across both modes. The [comparison](compare.mjs) pins the same policy
code, stack peak and per-syscall counts as the [previous wallet study](../wallet-v17/).
Each committed Type invocation made seven transaction loads across the
whole program. The [first](a-execution.json) and [second](b-execution.json)
call lists retain the descriptor, digest, transaction identity and result.

This node trial covers the single-Cell CPC policy and the standard wallet.
The six other entries have compiler and SDK checks in this study. The
trial confers no production equivalence or deployment approval.

## Reproduce

Use a full clone with the [wallet dependencies](../wallet-v17/README.md#reproduction)
and TypeScript 5.9.3 on PATH. Build the native compiler at [compiler.rev](compiler.rev)
and set `CELLC` to the absolute path of the resulting executable.

```sh
./research/checked-v17/replay.sh ../CellScript ../ckb-sdk-rust
```

The script rebuilds all seven entries and replays the archived receipts
with the [pinned driver](driver.rev). Set `CKB_BIN` to the local integration
binary from [node/ckb.rev](../../node/ckb.rev) and append `--fresh` to run
two new private chains.
