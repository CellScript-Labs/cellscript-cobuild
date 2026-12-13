# Preserving an authorization across a second transaction segment

The [signed deployment](signed.json) runs the original message Type and
the [v16 Type](../authoring-v16/source/src/message.cell) on separate inputs.
Both use Cryptape's original Locks and auth program. CKB 0.207.0 committed
one deployment and ten signed transactions. The node rejected 22 controls
and successfully evaluated two prefixes and four re-signed variants.
Independent VM replay checks the expected Script groups, exits and cycles.

[Twenty signer records](coverage.jsonl) cover both arms in execution order.
For each arm the mint and rotation each have two signers, burn has one,
and payment has two. In mint a single message occurs at slot 1 even for
the owner of non-adjacent inputs 0 and 2. Payment uses the message-free
domain. The final three records are the first segment on its own, that
same segment after extension, and the new signer's segment.

| Step | Original cycles | CellScript cycles |
| --- | ---: | ---: |
| Mint | 6,243,371 | 6,225,527 |
| Rotate | 6,282,910 | 6,243,123 |
| Burn | 3,117,237 | 3,086,407 |
| Payment | 6,172,465 | 6,171,254 |
| First segment, dry run | 3,126,927 | 3,122,392 |
| Settlement | 6,309,565 | 6,287,136 |

These are whole transactions with different code identities, OutPoints,
digests and signatures. Payment and settlement do not invoke the Type.
No per-instruction compiler comparison follows from these totals. The
deployed CellScript Type occupies 4,784 ELF bytes.

## What changed at settlement

One input and one output turn into two of each. The transaction grows
from 578 to 929 packed bytes. Witness 1 changes from an extra to an
input-aligned slot, retaining all 181 bytes. Its signer binds the exact
message, first input, observed Cell and data, first output and data and
three dependencies. The next signer binds the next input and output with
zero dependencies. Both hash the four little-endian counts in order.
The first digest stays fixed while its coverage descriptor changes.

[Application code](segment.rs) checks the protocol-specific selection
after the independent replay has decoded and re-encoded each witness.
It resolves actual Cells, compares the generic checker digest with the
reference implementation and recovers each signer. The checker rejects
an altered since, output data, output, dependency order, count, seal or
short witness on either arm. A changed seal and a changed encoded count
can both preserve the digest under the old selection. Neither preserves
the original witness. Wrong owner and changed observed data also fail.

This checks one two-party exchange. Layout, participant rights, approved
extension, signature verification and chain observations stay with the
application and deployed Scripts. A preserved digest grants no general
permission to append to arbitrary transactions.

## Reproduce

Use a full clone with [the driver commit](driver.rev), the toolchain and
reference prerequisites from [the project](../../README.md), a CellScript
checkout containing [the checker commit](compiler.rev) and a sibling
ckb-sdk-rust clone containing v5.1.0. Set CKB_SDK_ROOT for a different
location. The runner uses separate temporary Git archives and a locked
[driver dependency set](node.lock). The default run compares every saved
message record byte for byte. The second creates disposable keys on an
isolated chain and writes fresh receipts under COVERAGE_CACHE.

```sh
research/segment-coverage/replay.sh /path/to/CellScript
CKB_BIN=/path/to/ckb research/segment-coverage/replay.sh /path/to/CellScript --fresh
```
