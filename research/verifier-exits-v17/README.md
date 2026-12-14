# CPC verifier process review on 0.40

**Local node results.** Two disposable deployments with
[CellScript 1cc0aca7](https://github.com/CellScript-Labs/CellScript/commit/1cc0aca72963cfc32ae3f50d6d7341f0986e9873)
reproduced the 196 call records, ten Type images and 44 refusal outcomes
from the prior wallet study. Each deployment checked 76 preflights,
22 signed reconstructions and 22 altered verifier exits. The SDKs
agreed on 68 checkpoints and 158 ordered approvals per deployment.
The [previous receipts](../ordered-reads-v17/) cover transaction reads
and dispatch. They predate the verifier exit checks.

The [first](a-node.json) and [second](b-node.json) node reports contain
44 layout reviews across ten submitted transactions. All ten reached
one confirmation. All ten reopened sessions rejected a substituted
body with the original raw hash and observed the original inclusion.
These results cover same-process restoration on local integration chains.
An offline run replayed both deployments from the saved files. It matched
the VM events, verifier outcomes and signed layouts byte for byte.

## What the replay measures

The CPC Type computes one digest for all policy members. The
[observer](events.rs) passes the parent steps, raw program bytes, arguments,
process identity and normal child exits from one VM run to the SDK.
The driver also records the digest, arguments and exit codes independently.
A yielded VM supplies no exit. Loader and scheduler failures must fail
the replay.

The [process observer](status.rs) checks the parent SPAWN arguments
against the actual loaded strings and the image against resolved CellDep
2 and the verifier build. It follows each PID from SPAWN through WAIT
and compares the signed byte written to the parent with the observed
exit. The native reviewer checks that the declared verifier accepts
that encoding and maps only a rejecting child to PolicyError::Signature.

The [generated SDK comparison](status.mjs) reconstructs the selector,
unframed proof, personalized raw transaction digest and 20-byte member
key from the policy and the packed candidate. It compares all four
hex strings with the native observation. A changed image must fail
review. Synthetic SPAWN and WAIT failures must retain exit 1. These
controls exercise the SDK, not a failed node syscall. The archived
status files contain byte positions, widths, process IDs and outcomes.
Raw argument logs and preflight transactions stay in the temporary run.

Both SDKs resolve the Lock in physical witness one with a maximum
payload of 408 bytes. The independent table decoder and the packed
CKB reader check the same selection. Every proof must begin at the
same position relative to its witness and to the full transaction.
Successful approval consumes the entire Lock. A rejected preflight
can leave later reservations unread.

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

The [session recorder](finalized.rs) keeps the v9 signing schedule, final checkpoint and
application receipt in the temporary run directory. Forward submission
and restoration after reversed policy approvals must produce the same
receipt. The extension case takes a fresh complete checkpoint after
the two remaining signatures. The earlier partial checkpoint stays in
the extension comparison.

The recorder derives the policy again and replays approvals in checkpoint
order. The independent comparison rebuilds each partial WitnessArgs table
from its initial reservations and the accepted seal bytes. At each step
the wallet must see that candidate and the correct ready set. Policy
members can sign in parallel. The wallet waits for all of them. Its
message size interval includes the two u64 length words, a zeroed head
and an extra witness carrying 45–108 bytes per framed ECDSA proof or
96 bytes per fixed proof. The original reservations can have other widths.

The native and generated schedules must agree on every original
reservation, its unsigned packed offset, its current offset in the Lock
and the candidate, the encoded width and the hash of any accepted seal.
The comparison reconstructs the unsigned and current WitnessArgs tables
separately. A framed proof starts four bytes after its seal begins.
After checkpoint replay, the last positions must also match the receipt.
The same checks apply after a refused batch and a successful batch in
reverse order. The public wallet rows keep only the unsigned offset,
current offset and encoded width of each seal alongside the candidate hash.

Each deployment also requires 30 [delayed approvals](out_of_order.rs)
outside the 98 normal stages. Withhold each policy response in turn
when a later member has already answered. Replay the checkpoint, keep
all accepted bytes and frame just the missing proof at maximum width.
The selector must run on this exact transaction. The VM must stop at
the gap with verifier exit 1 and Type exit 48. The generated SDK checks
each observed process. Review must preserve the original checkpoint.
Supplying the delayed approval must produce the ordinary wallet request
and the identical policy-only transaction.

The generated wallet calls `previewCpcApproval` for 54 ordinary policy
requests and the 30 delayed replies. Every preview must identify the
original request and match the restored candidate, the transaction
observed by the Type and the complete list of encoded proof ranges.
The independent encoder uses the approved seals and maximum-width
zero proofs for missing members. Only the measured child prefix can
establish which verifiers ran.

The [wallet comparison](schedule.patch) also checks the generated
TypeScript schedule against Rust at 98 signing stages and two reservation
changes per deployment. Each must agree on dependencies, message bounds,
readiness and the packed candidate hash. The host session ID stays local.
The comparison rebuilds all 100 candidates from the original transaction
and final seal bytes, including the one-byte reservation before rotation.
The fourth member signs the same digest again under a new request using
the fixture's deterministic Schnorr signer. Only the first three approvals
can be imported. The public layout records retain the candidate hashes
and dispatch positions. The full progress logs stay in the temporary run.

The [independent comparison](finalized.mjs) reads the CKB transaction
and both WitnessArgs tables from the packed bytes. It derives the
wallet and policy ranges from the Lock fields, algorithm encodings and
the measured child inputs. It compares every position to the receipt,
including the four-byte ECDSA framing removed before dispatch. It also
recomputes the request, checkpoint, receipt and transaction commitments
with the generated SDK. A wallet must depend on exactly the policy seals
stored in its transaction. All lanes for each operation must agree on the
signed bytes and ranges in both assurance modes.

The same signatures also enter a fresh session in one batch, in descending
policy writer order. The driver first tries an early wallet, a stale
request, a duplicate writer when possible, and a changed signature in
the last reply. Every refusal must preserve the unsigned bytes, empty
checkpoint and complete ready set. A valid batch is saved before wallet
approval. A new session must replay that checkpoint, produce exactly
the original wallet request, and agree with sequential signing on the
final bytes and application receipt. This restored session supplies the
transaction to the node driver. The comparison covers response handling.
It does not measure concurrent key operations.

The layout files export final byte ranges, seal hashes, transaction
commitments, response order and the names of rejected controls. Keep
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

## Recover an admitted session

The [recovery driver](restart.rs) resolves the input and code dependencies
on the same disposable node and binds the single-cell action, its current
Lock and any current Type to a zero-fee attempt. It writes both packed
transactions, the v2 signing identity and a separate commitment into
write-once files in the trial's private directory before the single send.
This fixture trusts that local directory.

After normal confirmation, the driver drops its tracker and reconstructs
an observation-only client from those files in the same process. The
first control substitutes the unsigned body in a committed response.
The observer must refuse it even though the raw hash is unchanged.
The next two node observations surround a tip query. They must identify
the original signed bytes, block, height and transaction index. The trial
mines no blocks between the two clients, so their tips and depths must agree.

The saved node report includes the recovery identity and its commitment.
The fresh comparison ties the receipt to the full independent reservation.
Offline replay can use a different build directory. It recomputes the
stored recovery commitment and checks both packed transaction hashes
against the replay. The trial does not simulate an operating system crash
or a lost network response.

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
in place of `--fresh`. The repeat compares event, status and layout files byte
for byte alongside the existing receipt checks. Both runs also compare guest
images, stack usage, syscall counts, refusal locations and signing paths
against the previous wallet study. These checks apply to the pinned
hex4 verifier and CPC Type only.

To check the [saved files](receipts.sha256) and repeat their VM execution
without sending any transactions, run from the repository root.

```sh
(cd research/verifier-exits-v17 && sha256sum --check receipts.sha256)
./research/verifier-exits-v17/replay.sh ../CellScript ../ckb-sdk-rust research/verifier-exits-v17
```
