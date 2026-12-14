# Collecting CPC proofs in a generated wallet

A signer may return a valid signature for a different proposal with
the same policy digest. The [wallet](wallet.mjs) records the request ID
before dispatch. A new process starts with the same unsigned transaction,
spent Cell, deployment and recorded requests. It supplies the returned
proofs to [prepareCpcSigning](https://github.com/CellScript-Labs/CellScript/blob/f25049d76a60176e30cb9e8a70c21ebd7d9b81fc/docs/CELLSCRIPT_SIGNING_TRANSCRIPT.md#collecting-cpc-proofs-in-a-generated-wallet).
The SDK checks the request associations, frames the proofs and computes
the Lock message over the actual second witness. Only a verified final
Lock response releases the packed transaction.

The [Rust driver](generated.rs) checks the SDK before each signer runs
and after assembly. A separate [host verifier](verifier/src/main.rs)
uses libsecp256k1 to check canonical low-S DER signatures with compressed
keys, BIP340 signatures with x-only keys and recoverable wallet signatures.
It checks the corresponding public key identity in each case. The policy
child uses k256. Keys for signing stay in the local fixture.

## Reading the results

Each deployment created the policy, handed it over, added a second
algorithm, rotated both keys and exercised the replacement pair. Both
the developer and architect SDKs started from one byte per member and
again from each member's maximum width. Each assembly had to match the
complete signed bytes from Rust even when member responses arrived in
reverse order. The [checks](check.mjs) also bind each final transaction
hash to the successful measured execution in the matching mode and lane.

| Deployment | Requests checked | Assemblies | Committed | Node refusals | Rotation cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| [A](a.json) · [stages](a-stages.json) · [executions](a-signed.json) | 76 | 22 | 5 | 22 | 16,688,172 |
| [B](b.json) · [stages](b-stages.json) · [executions](b-signed.json) | 76 | 22 | 5 | 22 | 16,706,194 |

The counts include repeated constructions of the same five transactions
on each chain. Each node rejected 21 Type controls and one stale Lock
signature. Separately the wallet flipped one bit in each response in turn
and required rejection before returning any packed bytes. Cycle counts
cover the signed transaction's Script groups. Host checks run off chain.

The [host verifier check](review-proofs.mjs) separately reads the node's
Lock fields. It verifies 12 DER proofs, ten BIP340 proofs and ten wallet
signatures. A different identity, a changed digest and a truncated proof
must each fail for all 32 responses.

## Reviewing a changed reservation

For the four-member rotation the Rust driver also exercises a partial
layout with reservations of 108, 96, 108 and 1 bytes. Extending the last
reservation to 96 bytes invalidates the old request IDs. The Rust
[extension check](../extension-review/) and the generated
[wallet review](https://github.com/CellScript-Labs/CellScript/blob/f25049d76a60176e30cb9e8a70c21ebd7d9b81fc/docs/CELLSCRIPT_SIGNING_TRANSCRIPT.md#resizing-cpc-approval-reservations)
independently check each reservation and every previous signature.
Before the fourth request, the trial compares the previous candidate, new
unsigned proposal and maximum permitted partial import byte commitments.
The [A](a-resize.json) and [B](b-resize.json) reviews include the old and
new coordinates and each proof commitment for both assurance modes.

The wallet explicitly selects the first three writers. The SDK checks
their proofs under the new requests and supplies the associations to
the next process. The fourth member and wallet recover the same IDs as
in the full layout and sign again. A changed eligibility record, the
fourth writer and an early wallet selection each fail. Refusing all
transfers leaves the unsigned proposal intact.

The [previous run](https://github.com/CellScript-Labs/cellscript-cobuild/tree/f29ecb764e20e874ad568dabab4004b1b727fe00/research/wallet-signing)
used hand-written response associations. Both builds emitted the same
policy ELF. The fresh keys and transactions differ across runs, so their
cycle counts cannot isolate any effect of a host SDK change.

The fixture trusts its integration network, known predecessor and
[unanimous policy](../branch-review/policy/). A deployed wallet must
authenticate the network and live Cell, admit the verifier and Lock
code, approve the transaction and check all Script groups. The request
ID is public coordination data. It grants no authorization by itself.

## Reproduction

Use Rust 1.97.1 with riscv64imac-unknown-none-elf, Node 22.18 or later
and Git clones containing the [driver](driver.rev), [compiler](compiler.rev)
and [CKB Rust SDK](../signing-stages/sdk.rev). From the repository root,
rebuild and compare the 20 [saved files](receipts.sha256) without
starting a node.

```sh
research/wallet-signing/replay.sh ../CellScript ../ckb-sdk-rust
```

For two new local chains, prepare [the CKB checkout](../../node/ckb.rev)
at .deps/ckb and set CKB_BIN to its executable.

```sh
research/wallet-signing/replay.sh ../CellScript ../ckb-sdk-rust --fresh
```

Fresh runs use new OutPoints and can differ in signatures and cycles.
Public files go into a new directory below CPC_CACHE, which defaults to
target/wallet-signing. Request journals, private checkpoints and node
data stay in the temporary run directory and are removed on exit.
