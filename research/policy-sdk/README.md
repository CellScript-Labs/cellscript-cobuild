# Reviewing unanimous CPC rotations in a wallet

The [generated TypeScript SDK](https://github.com/CellScript-Labs/CellScript/blob/8c3d4cfb0c8118d7bff91e79ebd5ba64617dfc30/docs/CELLSCRIPT_SIGNING_TRANSCRIPT.md#reviewing-cpc-transitions-in-a-generated-wallet)
reconstructs the policy message and the Rust rotation context from the
packed transaction, the previous Cell and trusted deployment parameters.
The [local reader](review.mjs) owns the 88-byte policy format, verifier
hash and permitted move from algorithm 0 to 7. It reconstructs each spent
Cell from the deployment or the preceding transaction. The expected
members and digests in the Rust receipt are used only for comparison.

## Recorded local CKB runs

Each run commits creation, handover, adding a second algorithm,
replacing both keys and exercising the new pair. The standard wallet
signs after the policy proofs. Each node rejected 21 Type controls and
one stale wallet signature. Cycle totals include the transaction's
Script groups and depend on the exact signed bytes.

| Trial | Node receipt | Signed wallet bytes | Checkpoints | Rotation cycles |
| --- | --- | --- | --- | ---: |
| A | [Transactions](a.json) | [Wallet inputs](a-wallet.json) | [Public summaries](a-checkpoints.json) | 16,750,485 |
| B | [Transactions](b.json) | [Wallet inputs](b-wallet.json) | [Public summaries](b-checkpoints.json) | 16,749,124 |

For each assurance mode the SDK checked ten signed transactions, 22
approval ranges and 20 proposals with zero-filled reservations. One
proposal uses a single byte per member and the other uses each member's
maximum encoded width. Both must reproduce the same approval order,
raw hash, descriptor, CPC digest and context as the assembled transaction.
The SDK rejected 128 malformed reviews per mode. Changing a proof byte
preserved the policy digest while changing the standard wallet message.
Changing the chain or genesis changed the context and preserved the
CPC digest.

A wallet must authenticate the network and the live Cell, admit the
bundle and verifier code, and check each proof separately. This harness
uses known local deployments. The unauthenticated transaction alone cannot
establish the policy's identity. A well-framed signature can be invalid.
These measurements cover only the [unanimous policy](../branch-review/policy/).

## Reproduction

Use Rust 1.97.1 with the riscv64imac-unknown-none-elf target, Node 22.18
or later, and Git clones containing the [driver](driver.rev),
[compiler](compiler.rev) and [CKB Rust SDK](../signing-stages/sdk.rev).
Run from the repository root.

```sh
research/policy-sdk/replay.sh ../CellScript ../ckb-sdk-rust
```

The offline run validates the [receipt checksums](receipts.sha256),
rebuilds the driver and compares the newly generated evidence against all
16 files. It reuses the [checkpoint checks](../checkpoint-review/) and
the source edits for [explicit Lock fields](../explicit-fields/). The
stored sessions use the current field syntax. The driver never upgrades
an old checkpoint. It creates a separate private directory for each run.

For new deployments, prepare [the pinned CKB tree](../../node/ckb.rev)
at `.deps/ckb`, set `CKB_BIN` to its executable and run

```sh
research/policy-sdk/replay.sh ../CellScript ../ckb-sdk-rust --fresh
```

Each fresh run writes a new evidence directory below `CPC_CACHE` or
`target/policy-sdk`. Its OutPoints, signatures and cycle counts can differ.
Only public evidence files enter the directory. Keep private checkpoint
payloads, signing keys and node state out of version control.
