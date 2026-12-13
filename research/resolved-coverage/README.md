# Two Lock messages for the same signed spend

This [#145](https://github.com/CellScript-Labs/CellScript/issues/145)
experiment rebuilt the [native Type](../authoring-v16/source/src/native.cell)
with [9821163c6](https://github.com/CellScript-Labs/CellScript/commit/9821163c628570881425cf4257a44e07860f67e7).
A fresh local CKB 0.207.0 deployment ran the original Co-Build Lock, the
standard wallet and that Type. The original contracts and keys remain
separate from the CellScript implementation.

| Step | Bytes | Legacy Lock cycles | Standard Lock cycles | Type cycles | Node |
| --- | ---: | ---: | ---: | ---: | --- |
| [Mint](mint-coverage.json) | 886 | 3,051,877 | — | 5,875 | Committed |
| [Burn](burn-coverage.json) | 851 | 3,092,298 | 1,710,864 | 4,900 | Committed |
| [Burn with swapped inputs](reversed-coverage.json) | 851 | Both owners signed again | Both recovered | Exit 25 | Rejected |

[Signed bytes](mixed.json) include the setup, the two commits, a successful
standard-owner solo dry run and six rejections. [VM replay](mixed-groups.json)
checks the groups, recovers both signers independently of the new review
API and records the resources. The independently admitted Type is 2,328
bytes and uses 5,760 measured guest stack bytes for both successful calls.
These costs describe this deployment. The earlier
[mixed study](../../docs/MIXED_INPUT.md) used a different Type ELF and keys.

## What each signer covered

The old Lock signs the transaction hash, packed resolved Cells, length-prefixed
data and all extras under `ckb-tcob-sgohash`. The standard Lock signs the
transaction hash, its normalized native table and the extras under
`ckb-default-hash`. Both cover the same 44-byte burn request. The legacy
length occupies four bytes and the standard one occupies eight. Only the
standard signer directly covers the native table. [The application](coverage.rs)
checks equality of the two copies. The Type alone does not enforce it.

The checker rederived the five digests from actual OutPoints and observed
Cells. Both [admission modes](evidence.json) accepted the exact mint and
burn, compared materialized bytes and refused reversed placement. The
checker still reconstructs both reversed messages without any accepted
bundle. Signature validity cannot settle the Type placement conflict.

The review rejects stale Cell data and a changed transaction under the same
materialization. Independent probes change the extra, the table, a seal and
the order of resolved Cells. The generated [SDKs](check-entries.mjs) compare
the addressed request, extra and group positions. Neither SDK signs a frozen
slot. The node driver uses the original external signing procedures.

## Reproduce

Follow the [repository prerequisites](../../docs/SIGNED_NODE.md#reproduce).
Use Node 22 and local checkouts containing the compiler and SDK commits.

```sh
research/resolved-coverage/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
# For another disposable deployment set CKB_BIN as documented above.
research/resolved-coverage/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --fresh
```

The [driver](driver.rev) supplies the upstream, node, SDK and original
node utility pins. The [patch](driver.patch) extracts the new compiler
and adapter separately for both native builders. The replay always builds
the three CellScript programs from the v16 sources and verifies deployment
bytes. It checks exact group results, ordered coverage, descriptors and
digests across directories. It recomputes the assurance-specific binding
with an independent preimage for each local build. The [mint](mint-bindings.json)
and [burn](burn-bindings.json) bindings record one build. Absolute source
paths enter metadata and therefore change bundle hashes in other directories.
Never import those values into a different build.

This covers SighashAllOnly and standard secp256k1 for these transactions.
It does not certify the demo Lock's fallback behavior or establish OTX,
arbitrary third-party message layouts or production readiness.
