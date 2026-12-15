# CPC signing and verifier costs on 0.40

Two disposable integration chains ran the [pinned driver](https://github.com/CellScript-Labs/cellscript-cobuild/tree/2187c6ed6925ab00107f722ce884f2f7c19874c4/research/verifier-exits-v17)
with [CellScript b6cbf49a](https://github.com/CellScript-Labs/CellScript/commit/b6cbf49a0b373e8ba456c7d795afbe568fd09426).
The [first](a-node.json) and [second](b-node.json) reports record five
submitted operations each. Each reached one confirmation. The recovery
checks revisited the same signed bytes and inclusion. This is local
integration evidence.

Each deployment reviewed 76 preflights and 22 complete signed candidates.
Both SDK modes checked the candidates against actual Type runs. The
driver refused all 44 altered verifier exits across the two deployments.
It also checked 44 protocol rejection outcomes with their original
locations. The [earlier verifier study](../verifier-exits-v17/) keeps
its own compiler revision and signed transactions.

## Cost of the ten submitted operations

The [per-transaction ledger](cost.json) counts each submitted transaction
once, regardless of how many signing or reservation paths led to it.
The [reconciliation](cost.mjs) joins the node confirmation and child
events by signed transaction hash. It checks the raw hash, program digests,
ordered child counts, successful exits and matching SPAWN and WAIT counts.

| Scope | Cycles |
| --- | ---: |
| Wallet Lock | 17,225,920 |
| CPC Type parent instructions | 999,875 |
| CPC Type parent synchronous syscalls | 2,241,388 |
| External verifier execution across 22 children | 79,261,570 |
| Type scheduling and image loading | 612,930 |
| **All Type groups** | **83,115,763** |
| **All transactions** | **100,341,683** |

For each group, instruction and synchronous syscall cycles across all
images plus scheduling and loading must equal the group total. Both
groups must sum to the transaction observation. Parent costs include
policy checks and transaction reads. The totals cannot isolate the cost
of argument transport alone. Independently signed deployments can differ
in their transaction bytes and cryptographic execution costs.

## Reproduction

Use the [wallet prerequisites](../wallet-v17/README.md#reproduction),
a complete Git checkout and the [recorded compiler](compiler.rev).
From the repository root, run the following to check the [receipts](receipts.sha256)
and repeat the VM and SDK checks offline.

```sh
./research/verifier-cost-v17/replay.sh ../CellScript ../ckb-sdk-rust
node research/verifier-cost-v17/test-cost.mjs
```

The second command checks that a changed cost, WAIT count, child image,
signed identity or final child status fails reconciliation. To obtain
new node observations, set `CKB_BIN` to the pinned integration binary
and pass `--fresh` to the replay. It prints the new evidence directory
and writes the corresponding cost ledger there. Only saved evidence
replay compares the ledger byte for byte.
