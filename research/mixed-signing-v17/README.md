# Two owners reviewing one native burn

This [#144](https://github.com/CellScript-Labs/CellScript/issues/144) and
[#145](https://github.com/CellScript-Labs/CellScript/issues/145) experiment
uses the [v17 translation](../checked-v17/translation.rev), [CellScript
0.40](https://github.com/CellScript-Labs/CellScript/commit/8ce2dff0e2da4d9f5efaff40c365bbdfd9a1e5f6)
and the [pinned SDK](../mixed-bundle/sdk.rev). Both builder modes produced
the same signed 851 bytes. The [local node](mixed.json) committed those
bytes. The [VM replay](mixed-groups.json) independently recovered both
owners and ran the original Co-Build Lock, the standard Lock and the
translated Type.

## What the two owners approved

| Witness | Owner | Contents on burn | Direct signature coverage |
| --- | --- | --- | --- |
| 0 | Standard Lock and native Type | 133-byte table including the 65-byte Lock seal and 44-byte input type | Standard signer with its own seal zeroed |
| 1 | Original Co-Build Lock | 81-byte raw group head including its 65-byte seal | Neither digest includes this slot |
| 2 | Shared operation | 44-byte addressed burn | Both signers |

The standard Lock uses `ckb-default-hash` and an eight-byte length for
the extra. The original Lock uses `ckb-tcob-sgohash`, the resolved inputs
and a four-byte length for that extra. See the [ordered reads](burn-coverage.json).
The [application policy](session.rs) checks equality of the two operation
copies before approval. Changing only the native operation to mint changes
the standard digest and leaves the original digest unchanged. Policy
refuses the mismatch. The Type alone does not check this equality.

1. [The driver](approval.rs) resolves both group heads before requesting
   a signature. With both seals empty, both builders verify live inputs,
   dependencies and outputs. The [generated SDK checks](wallet.mjs)
   recompute both digests and verify group order and field sensitivity.
2. The original signer follows the upstream procedure. It owns the raw
   slot. The application recovers its key and freezes the entire slot.
   Replacing its seal changes the packed hash. Reconstructing the empty
   slots must reproduce the complete preview. Both wallets check the
   resulting [Developer](developer-request.json) and
   [Architect](architect-request.json) requests. The standard signer also
   rehashes the normalized table and extra independently.
3. Each signing session has one writer for the standard Lock field. The
   standard digest is identical in both modes. The request and
   checkpoint commitments are specific to each mode. The driver rejects
   cross-mode responses, a changed seal, swapped checkpoints and swapped
   commitments. A new process restores each session using the commitment
   retained by its parent, then checks the receipt and all signed bytes.
4. The [compiled-source](developer-final.json) and
   [independent](architect-final.json) paths dry-run the signed transaction
   and check pool admission. The ordinary two-signer route must reproduce
   both results before submission. The driver submits once, compares the
   complete committed transaction including witnesses, checks the live
   outputs and checks consumption of both inputs.

## Recorded execution

| Step | Bytes | Original Lock cycles | Standard Lock cycles | Type cycles | Total cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mint | 886 | 3,075,910 | – | 5,849 | 3,081,759 |
| Burn | 851 | 3,091,296 | 1,723,548 | 4,868 | 4,819,712 |

The Type ELF is 2,280 bytes. Its measured peak guest stack is 5,664 bytes
in both calls. Costs describe this deployment and vary with fresh keys.
Six negative dry runs cover an edited mint extra, each stale seal, a
jointly signed wrong operation, reversed placement and the original
owner's solo spend. Both owners sign again for the reversed order.
Both signatures recover, yet the Type rejects the slot collision with
exit 25. The standard owner's solo spend succeeds.

## Reproduce

Use a full clone with the commits in [driver.rev](driver.rev) and
[compiler.rev](compiler.rev), Node 22.18 or newer, and the
[reference build prerequisites](../../docs/SIGNED_NODE.md#reproduce).
Run from this repository's root.

```sh
./scripts/prepare.sh --node
./scripts/reference.sh
research/mixed-signing-v17/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
CKB_BIN=/path/to/ckb research/mixed-signing-v17/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --fresh
```

[Replay](replay.sh) rebuilds three translated ELFs in both modes and checks
the recorded v17 hashes. It applies the [signing changes](signing.patch)
over the pinned [coverage driver](../resolved-coverage/). The offline
run checks the [receipt hashes](receipts.sha256), replays signed groups,
reconstructs the three wallet states and compares ordered coverage and
digests. Checkpoint recovery and node observations require a fresh run
for live validation. Build paths contribute to bundle identities.

Use the pinned CKB integration build from [node/ckb.rev](../../node/ckb.rev)
for fresh execution. The driver creates disposable keys and exports only
public evidence. The parent retains checkpoint commitments in memory.
This test covers a local process restart, two singleton Lock groups and a
single native Type. It makes no production deployment, crash durability,
general OTX or arbitrary external verifier claim.
