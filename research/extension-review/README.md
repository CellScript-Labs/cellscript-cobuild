# Reviewing CPC approvals before a wallet signs

A policy rotation needs two signatures from the current members and two
from their successors. The ordinary funding Lock signs after all four.
We changed just the last member's reservation in the extra witness from
one byte to 96 bytes. The four policy signers still see the same digest.
The fourth approval now has a different permitted write.

The [driver](rotation.patch) restores four partial responses and requests
an [extension review](https://github.com/CellScript-Labs/CellScript/blob/34bb03f4a39ba3be96a76f4e9a4ac35ee07ed583/crates/cellscript-ckb-adapter/src/protocol_bundle/signing/import.rs).
It compares the full unsigned transaction with a reconstruction of the
only edit the application permits. The Rust adapter recomputes the review
before asking which signatures to keep.

| Writer | Role | Reservation in the new transaction | Result |
| --- | --- | --- | --- |
| 0 | Current ECDSA member | 108 bytes | Retain with permission |
| 1 | Current BIP340 member | 96 bytes | Retain with permission |
| 2 | Incoming ECDSA member | 108 bytes | Retain with permission |
| 3 | Incoming BIP340 member | 96 bytes | Request again |
| 4 | Funding Lock | 65 bytes | Wait for all four approvals |

The ECDSA slots include a little-endian length and a bounded proof. A
changed review, selecting writer 3 for reuse or including the unsigned
wallet fails. An empty selection preserves the unsigned transaction.
The old response for writer 3 fails even after the first three responses
have been verified again. The deterministic signer reproduces the same
proof under a new request. The [dispatch logs](a-preflight.json) show
the new request before the wallet signs.

## Independent checks

The [SDK replay](selection.mjs) starts with the final packed transaction.
It splits the two variable and two fixed proofs, restores placeholders,
rebuilds the WitnessArgs lengths and adjusts the packed transaction and
witness vector lengths. For each assurance mode it checks 16 rotation
requests across compact, full, partial and extended preparations. It
compares every candidate commitment using the generated SDK's signing
message function. It also checks the writer identities, predecessor
sets, permitted edits, seal hashes, policy digest and final transaction.
Each deployment has nine additional local controls. Eight change the same
fields in both reports, including the predecessor list, proof commitments
and permitted edits. The ninth removes the fourth signing request from
both logs. The SDK replay must reject each control independently of
agreement between the two reports.

The application still approves the change and authenticates resolved
inputs. The adapter checks the preparation, selected responses and
dependency graph. The original secp256k1 Lock checks the funding
signature. The CPC Type calls a separately deployed verifier four times
during rotation. The [caller review](../branch-review/) and [resolved
wallet checks](../resolved-wallet/) run for each deployment. These
experiments cover a unanimous single-Cell policy on local CKB nodes.

## Results on two fresh chains

Each trial committed initialization, migration, hybrid authorization,
rotation and subsequent use. Each rejected 22 controls. Across both
trials the two SDKs reconstructed 64 rotation requests. All request
counts include both assurance modes.

| Observation | A | B |
| --- | ---: | ---: |
| Transactions and controls | [5 committed](a.json) | [5 committed](b.json) |
| Extension reviews | [2](a-extension.json) | [2](b-extension.json) |
| All pre-dispatch requests | [76](a-preflight.json) | [76](b-preflight.json) |
| Signed candidates | [22](a-signed.json) | [22](b-signed.json) |
| Executed digest calls | [98](a-execution.json) | [98](b-execution.json) |
| Type calls for committed steps | [A](a-calls.json) | [B](b-calls.json) |
| Wallet scope and packed bytes | [A](a-wallet.json) | [B](b-wallet.json) |
| Rotation cycles | 16,753,505 | 16,726,808 |
| Type group cycles including children | 15,033,316 | 14,999,615 |
| Funding Lock cycles | 1,720,189 | 1,727,193 |
| Type parent instructions | 62,801 | 62,813 |
| Type parent observed stack bytes | 17,872 | 17,872 |
| Type parent guest page bytes touched | 45,056 | 45,056 |

The Type ELF is 24,424 bytes. The earlier single-caller control is
23,600 bytes. Both match their [pinned digests](../branch-review/guests.sha256)
across compiler revisions and assurance modes. This is a host workflow
change. Keys and transactions differ between trials. Cycle counts for
these deployments cannot establish a speedup.

## Reproduction

Use Rust 1.97.1 with `riscv64imac-unknown-none-elf`, Node 22.18 or newer,
Git, patch and sha256sum. Use full histories of this repository,
[CellScript](compiler.rev) and the [CKB SDK](../signing-stages/sdk.rev).
Run from the root of this repository.

```sh
research/extension-review/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
research/extension-review/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --guests
```

The [launcher](replay.sh) extracts the [driver](driver.rev) and its
pinned dependencies, then checks the [14 receipt files](receipts.sha256).
The guest comparison rebuilds the control and branched policies.
For new trials, prepare the [pinned CKB checkout](../../node/ckb.rev)
under `.deps/ckb`, export `CKB_BIN` pointing at the matching CKB 0.207.0
executable and append `--fresh` to the first command. New evidence goes
to a unique directory in `CPC_CACHE` or `target/extension-review`.
