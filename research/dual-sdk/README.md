# CPC signing sessions on the v16 compiler

At [48f9aa41b](compiler.rev) the signed artifacts retain the 24,072-byte
executable and data hash in the [session v3 study](../session-v3/).
The [first](e.json) and [second](f.json) local node runs use different
test identities. Each transaction reconstructs the wallet and member
requests in Developer and Architect mode. Compact and full placeholders
lead to identical final transactions within a run. Extending a partial
rotation must preserve the authorizations already collected.

| Transition | First run, cycles | Second run, cycles |
| --- | ---: | ---: |
| Initialize | 3,169,122 | 3,172,514 |
| Migrate | 4,574,280 | 4,572,442 |
| Hybrid | 4,550,359 | 4,580,843 |
| Rotate | 7,379,775 | 7,312,574 |
| Exercise successor | 4,511,267 | 4,567,540 |

Both runs used CKB 0.207.0 on isolated integration chains and recorded
sixteen refusals each. Cycles include the wallet and the pinned external
auth child. The parent stack peaked at 17,520 bytes. The policy exercises
recoverable ECDSA and BIP340. These measurements cover a single policy
Cell and these two algorithms. The complete approval contract, signed
bytes, group reports and failure positions are in the linked records.

## Reproduce

Use the prerequisites of [session v3](../session-v3/), including the
pinned SDK and Fiber revisions. The default replay checks the two
[paired span controls](../paired-spans/cpc/) and the two new deployments,
then compares each complete receipt. The runner uses the v3 implementation
for all four and preserves the compiler identity that produced each pair.

```sh
research/dual-sdk/replay.sh
CKB_BIN=/path/to/pinned/ckb research/dual-sdk/replay.sh --fresh
```

Fresh runs create two new local deployments. The signatures, transaction
hashes and costs can vary. Their receipts stay under the compiler
revision in `target/dual-sdk` or the specified `CPC_CACHE`.
