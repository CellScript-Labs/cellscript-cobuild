# Recovering a CPC rotation from a signing checkpoint

The funding wallet can disconnect after the first policy signature or
after all policy members have signed. On reconnect it needs the same
transaction, the exact proof bytes and a reliable way to detect a stale
snapshot. We exercised [signing session v6](https://github.com/CellScript-Labs/CellScript/blob/6829f158a4045d6fe302a36e22180d280b538465/docs/CELLSCRIPT_SIGNING_TRANSCRIPT.md#resuming-a-session)
on two fresh CKB 0.207.0 deployments of the [single-Cell policy](../branch-review/policy/).

## What the wallet checked

The [Rust driver](checkpoints.patch) saves a checkpoint after each policy
response. It retains the current commitment separately in memory. For
every save it rejects the previous bytes with the new commitment and the
new bytes with the previous commitment. A fresh session restores the
approvals, reproduces the checkpoint and reports the same writer states.

At rotation, the old preparation has four proofs and one unsigned wallet.
Changing the last member's reservation invalidates that checkpoint on the
new preparation. The [extension review](../extension-review/) allows three
proofs to carry over. A checkpoint taken there restores exactly those three
responses, with the fourth writer ready and the wallet waiting. Reusing it
on the old preparation fails. A new fourth response unlocks the wallet.

For each completed full or compact session the driver submits the policy
approvals in reverse order, then the wallet signature. It saves and restores
that state before executing the final Type and checking the transaction
against the forward order. A complete signer set still requires final
verification.

## Results

| Measurement | [Deployment A](a.json) | [Deployment B](b.json) |
| --- | ---: | ---: |
| Committed policy transitions | 5 | 5 |
| Refused controls | 22 | 22 |
| [Partial checkpoints A](a-checkpoints.json) and [B](b-checkpoints.json) | 48 | 48 |
| Checkpoints awaiting final verification | 20 | 20 |
| Approval entries across snapshots | 158 | 158 |
| Rotation cycles | 16,729,688 | 16,735,110 |
| Type group including children | 15,016,139 | 15,007,294 |
| Funding Lock | 1,713,549 | 1,727,816 |

Each column combines both assurance modes. Successive snapshots contain
some of the same signatures. Counts of approval entries include repeats.
The [SDK check](check.mjs) recomputes the domain-separated checkpoint and
request commitments, checks the seal order and hashes the packed transaction.
It compares the result with the next preflight, extension review or signed
execution. Session-specific bytes stay in the disposable run directory.
The [stable records](receipts.sha256) retain candidate hashes and writer states.

The branched Type ELF stayed at 24,424 bytes. Both modes matched each
[pinned control and branched hash](../branch-review/guests.sha256).
Checkpointing is host work. These deployments measure no host speedup.
A real wallet needs rollback protection for its latest commitment and
independent authentication of its policy, inputs and verifier deployments.

## Reproduce

Use Rust 1.97.1 with the riscv64imac-unknown-none-elf target, Node 22.18
or newer, Git, patch and sha256sum. Supply full histories for the pinned
[driver](driver.rev), [compiler](compiler.rev) and [SDK](../signing-stages/sdk.rev).

```sh
research/checkpoint-review/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
research/checkpoint-review/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --guests
```

For fresh trials, prepare the [pinned checkout](../../node/ckb.rev) under
`.deps/ckb`, export `CKB_BIN` pointing at its executable and append
`--fresh` to the first command. Each run creates a new evidence directory
under `CPC_CACHE` or `target/checkpoint-review`.
