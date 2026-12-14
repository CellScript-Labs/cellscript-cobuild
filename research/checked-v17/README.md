# Co-Build entries and CPC wallet replay

[CellScript 1cc0aca7](https://github.com/CellScript-Labs/CellScript/commit/1cc0aca72963cfc32ae3f50d6d7341f0986e9873) built
[seven entries](entries.json) from the [application snapshot](https://github.com/CellScript-Labs/cellscript-cobuild/tree/5b0f200d6c816e83f8c612d138623e56ce4d3c0d).
Compiled and independent admission reproduced identical executable bytes,
effects, ordered proof records and runtime access inventories. Each mode
verified 178 proof records. The generated TypeScript builders passed 70
tests in each mode, with 14 conditional skips.

## Signed policy execution

The [first](a.json) and [second](b.json) local deployments from
[79fe860d](https://github.com/CellScript-Labs/CellScript/commit/79fe860d2e20c35b7e73a71800fe5347e59f8f39) both used
the checked 24,448-byte policy. Each committed initialization, migration,
hybrid authorization, rotation and exercise. Each rejected 21 Type
changes and one stale wallet signature at the expected program, location
and exit. Both modes reconstructed the rotation requests, retained the
first three proofs and requested a replacement fourth proof and final
wallet signature. Replay checked 32 proofs and 96 changes to proof
identity, digest or length.

The host observer checked ordered transaction reads and 196 calls
across both modes. The [comparison](compare.mjs) pins the same policy
code, stack peak and per-syscall counts to those two historical controls.
Each committed Type invocation made seven transaction loads across the
whole program. The [first](a-execution.json) and [second](b-execution.json)
call lists retain the descriptor, digest, transaction identity and result.

The [current driver](../verifier-exits-v17/) replays finalized transactions
and checks the verifier process through its exit. It verifies the 28
[current files](../verifier-exits-v17/receipts.sha256) against their own
checksums. The 20 [historical files](receipts.sha256) remain the reference
for comparing 196 call records, ten Type images and 44 refusal outcomes.
The fresh run creates new transactions on two private chains.

This node trial covers the single-Cell CPC policy and the standard wallet.
The six other entries have compiler and SDK checks in this study. The
trial confers no production equivalence or deployment approval.

## Reproduce

Use a full clone with the [verifier dependencies](../verifier-exits-v17/README.md)
and TypeScript 5.9.3 on PATH. Build the native compiler at [compiler.rev](compiler.rev)
and set `CELLC` to the absolute path of the resulting executable.

```sh
./research/checked-v17/replay.sh ../CellScript ../ckb-sdk-rust
```

The script rebuilds all seven entries and replays the verifier receipts
with the [pinned driver](driver.rev). Set `CKB_BIN` to the local integration
binary from [node/ckb.rev](../../node/ckb.rev) and append `--fresh` to run
two new private chains.
