# CPC verifier process review on 0.40

**Pending execution.** This directory contains the replay driver and
acceptance criteria for [CellScript 056cebeb](https://github.com/CellScript-Labs/CellScript/commit/056cebeb450330bbeab826345054690deb669671).
The [previous receipts](../ordered-reads-v17/) cover transaction reads
and dispatch. They predate the verifier exit checks.

## What the replay measures

The CPC Type computes one digest for all policy members. The
[observer](events.rs) passes the parent steps, raw program bytes, arguments,
process identity and normal child exits from one VM run to the SDK.
The driver also records the digest, arguments and exit codes independently.
A yielded VM supplies no exit. Loader and scheduler failures must fail
the replay.

The [comparison](check.mjs) expects 76 preflight reviews and 22 signed
reviews on each of two local deployments. Both SDK modes cover compact
and full reservations, partial rotation and extension. Every earlier
approval must match the committed proof and exit with zero. A pending
approval must reach the selected member with the framed control removed
from its payload. The verifier must exit with 1 and the Type with 48.
Wallet and signed reviews require all children to succeed. An early
layout rejection should create no child.

Before each first approval the driver repeats the probe, changing only
the exit event delivered to the SDK. The SDK must reject all 22 altered
observations per deployment while the original Type report stays equal.
The [driver patch](driver.patch) uses the compiler's VM observers directly.
The [dispatch patch](observer.patch) records accepted observations in
the same order as the signing reviews. The historical compiler, guest
and receipts remain pinned in their original directories.

## Reconcile the final transaction

The [session recorder](finalized.rs) keeps the v8 final checkpoint and
application receipt in the temporary run directory. Forward submission
and restoration after reversed policy approvals must produce the same
receipt. The extension case takes a fresh complete checkpoint after
the two remaining signatures. The earlier partial checkpoint stays in
the extension comparison.

The [independent comparison](finalized.mjs) reads the CKB transaction
and both WitnessArgs tables from the packed bytes. It derives the
wallet and policy ranges from the Lock fields, algorithm encodings and
the measured child inputs. It compares every position to the receipt,
including the four-byte ECDSA framing removed before dispatch. It also
recomputes the request, checkpoint, receipt and transaction commitments
with the generated SDK. A wallet must depend on exactly the policy seals
stored in its transaction. All lanes for each operation must agree on the
signed bytes and ranges in both assurance modes.

Only the final byte ranges, seal hashes and signed
transaction commitments are exported in the two layout files. Keep
private checkpoints and direct messages local. The receipt expresses the
application's verification. The VM observations and node results are
checked separately.

## Node admission and confirmation

On a fresh integration chain, the [node driver](node.rs) retains all
22 finalized transactions per deployment until the corresponding operation
reaches the submission stage. It checks the serialized transaction against
the original driver and requests an estimate and pool admission for every
reservation in both assurance modes. Each operation has four observations.
Rotation has two more for extension. All observations for the same bytes
must agree on the estimate, the separate pool cycle count and the zero fee.

Only the independent full reservation is submitted, once per operation.
The [submission hook](node.patch) retains the original dry run, block
generation, witness comparison, live output and consumed input checks.
The adapter reads the complete committed transaction twice and observes
one confirmation. Its inclusion block, number and transaction index must
match the original driver. This records a bounded observation on a local
node. It makes no finality claim.

The [node comparison](node.mjs) joins the two saved node files to the
independently decoded layouts and the five committed operations per
deployment. Offline replay checks the saved observations. It cannot
observe a new pool result or confirmation.

## Run

Use the [wallet prerequisites](../wallet-v17/README.md#reproduction),
including the pinned node executable in `CKB_BIN`. The compiler checkout
must contain [the recorded revision](compiler.rev). Run from a complete
Git clone containing [the driver revision](driver.rev).

```sh
./research/verifier-exits-v17/replay.sh ../CellScript ../ckb-sdk-rust --fresh
```

After successful completion keep the directory printed as `New evidence in`.
To replay the same signed transactions, pass its path as the third argument
in place of `--fresh`. The repeat compares both event and layout files byte for
byte alongside the existing receipt checks. Both runs also compare guest
images, stack usage, syscall counts, refusal locations and signing paths
against the previous wallet study. These checks apply to the pinned
hex4 verifier and CPC Type only.
