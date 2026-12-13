# Approving the next OTX signer

Two participants settle successive orders using the original Cryptape
Locks and auth program. The [driver](driver.patch) asks the second signer
for a proof only after it has checked the first signature against the
payment Cell, the proposed extension and both generated SDKs. A second
check covers the actual proof before node submission.

## What the wallets see

The first order spends one Cell. Its signed segment occupies witness
slot 1, after the input witnesses. The second order adds one input, one
output and a third witness. All 181 bytes of slot 1 survive at the same
absolute position, now aligned with input 1. The coverage descriptor
changes because the input set and witness count grow. The ordered message
updates and the digest for the first owner stay fixed.

The [application](approval.rs) checks the segment's exact encoding,
the first author's recoverable signature, the pinned OTX Lock program
and the second owner's zero-filled 65-byte reservation. The [wallet
check](append.mjs) separately packs the transactions and supplies the
resolved Cells to `reviewResolvedSegmentExtension`. Both SDKs compare
the complete prefix and extension records with the independent Rust
checker. They also review the new signer's segment. Each review rejects
a different owner, swapped selection, altered count, modified signature,
changed output data and reordered dependencies. The count and signature
edits leave the original digest unchanged under the old selection.

A fresh signature replaces only the second reservation. The two SDKs
repeat all checks. [The final comparison](results.mjs) requires both
wallets' ordered coverage and digests to match the proposed transaction
despite a change in its packed hash. The independent VM replay validates
the original witnesses and rechecks the transactions, exits and cycles.

## Measurements

| Local CKB 0.207.0 transaction | Original arm | CellScript arm |
| --- | ---: | ---: |
| First signed order, dry-run cycles | 3,137,811 | 3,141,600 |
| Complete settlement, cycles | 6,297,201 | 6,331,949 |

The [deployment](signed.json) committed ten spends and refused 22
controls. Its [four reviews](dispatch.jsonl) cover both arms before and
after approval. The [twenty signer records](coverage.jsonl) include
the earlier mint, rotation, burn and payment operations. A [second deployment](repeat/)
repeated the same controls with new keys. It used 3,116,360 and 3,103,483
cycles on the signed prefixes, followed by 6,294,710 and 6,256,265 cycles
on the settlements, in the same column order. The two Type
implementations run on the earlier lifecycle transactions. Settlement
only executes the upstream Locks. Its cycle differences reflect distinct
transactions and signatures. They cannot measure compiler overhead.

The witness format remains external. The host supplies the participant
policy, approved payment, program identities and permitted settlement.
The generated SDK does not write raw slots. This trial tests the external
review path. The compiler repository separately exercises signed prefix
import for prepared WitnessArgs sessions.

## Reproduce

Use the tools in the [project guide](../../README.md) plus Node 22.18
or newer. The [launcher](replay.sh) uses full Git histories for this
[driver](driver.rev), [CellScript](compiler.rev) and the
[CKB SDK](../mixed-bundle/sdk.rev). Build the native cellc binary at
the compiler pin.

```sh
export CELLC=/path/to/CellScript/target/debug/cellc
research/segment-approval/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

Append `--repeat` to replay the second deployment. The launcher checks the [saved hashes](receipts.sha256), rebuilds the
reference programs, checks identical Type bytes for both modes and
compares the reproduced reviews byte for byte. Set `CKB_BIN` to the
[pinned local integration binary](../../node/ckb.rev) and append
`--fresh` for new keys and a disposable development chain. New evidence
goes to a separate directory under `SEGMENT_CACHE` or
`target/segment-approval`. Set `REFERENCE_ROOT` to reuse prepared
dependencies in another directory.
