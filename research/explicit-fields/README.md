# Explicit Lock fields on the recorded CPC deployments

[Session v7](https://github.com/CellScript-Labs/CellScript/commit/7ccba5e205329d34b6e612d484cc3821e41f7c92)
requires the writer to name the field it may change. For the CPC
rotation the four member proofs occupy distinct ranges of the second
witness Lock payload. The final standard wallet owns the first witness
Lock payload. Every writer in this study declares `SealField::Lock {}`.

## Reproduce the comparison

Use the [checkpoint prerequisites](../checkpoint-review/), Rust 1.97.1,
Node 22.18 or later and local clones containing the [driver](driver.rev)
and [compiler](compiler.rev).

```sh
research/explicit-fields/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

[The replay](replay.sh) checks the original receipt digests before
creating temporary inputs. It updates the compiler label and supplies
the required Lock field for every writer in the expected extension
plans. The SDK comparison independently checks the field and rejects
both a missing declaration and a raw wallet declaration, including when
the two mode reports are changed together. It keeps the [recorded
signatures](../checkpoint-review/), ordered commitments to packed
candidates, operation selections, validation costs and exits unchanged.

Both modes build new sessions and reconstruct their own checkpoint and
request commitments. The stable comparisons cover 136 checkpoints and
316 approval entries across ten recorded transitions. The count includes
repeated approvals across snapshots. The two rotations used 16,729,688
and 16,735,110 cycles. The driver replays the two earlier deployments
offline. It does not import old checkpoints or submit new transactions.
