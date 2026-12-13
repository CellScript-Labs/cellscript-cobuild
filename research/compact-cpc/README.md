# One CPC verifier call for both signature layouts

The [policy](policy/src/main.cell) keeps the original authorization
identity, operation encoding, approval order and downgrade rules.
The [manifest](policy/Cell.toml) binds one helper to the exact Fiber
authentication program in CellDep two. The two algorithm selectors are
named byte constants. An unknown selector fails before invocation.
After validating the complete witness layout the helper reads two
32-byte words followed by a recovery byte or a third 32-byte word.
Argument order remains selector, proof, digest, owner. The prehash
personalization remains `cs-cpc-auth-v1`. The independent checker
covers the parent call and status mapping. The external verifier still
owns ECDSA and BIP340 verification.

The new parent occupies 23,648 bytes against 24,072, saving 424 CKB of
occupied code capacity at identical Cell layout. The 17,520-byte guest
stack peak and 45,056 touched guest bytes are unchanged. The CKB data
hash is `fe2bb0fb47c56cd7b0fca99231df53efaa21ccf4061705701403ce7cc8e18b8d`.
A new Data2 deployment has a different Type identity. An existing
policy needs authorization under its old rules to migrate.

## Paired CKB-VM comparison

The [fixture](cost.rs) builds the earlier source and this revision
with the [same compiler](compiler.rev). Each arm uses its own test
context. Both assign the parent the same synthetic Type hash, code
OutPoint and capacity for a given seed. These alternative states do
not represent a chain history. They let the experiment keep the entire
transaction, including all signatures, fixed. The driver uses only
deterministic local fixture keys. The live runs below use fresh keys.

| Operation | Parent instructions saved | Parent instruction cycles saved | Extra synchronous syscall cycles | Group cycles saved |
| --- | ---: | ---: | ---: | ---: |
| Initialize | 3,330 | 5,683 | 16 | 5,773 |
| Migrate | 8,341 | 14,249 | 40 | 14,315 |
| Hybrid | 8,341 | 14,249 | 40 | 14,315 |
| Rotate both keys | 16,756 | 29,136 | 58 | 29,184 |
| Exercise successor | 8,341 | 14,249 | 40 | 14,315 |

Both seeds produced those changes, including 106 cycles saved in
scheduling and loading per transaction. [The checks](check.mjs)
require unchanged wallet and verifier execution and compare the
signed bytes and digest commitments. Each step includes two additional
transactions with fresh wallet signatures. Shortening the proof
returns 47 and corrupting it returns 48 in the same Type group.
See the [twenty refusals and ten accepted pairs](comparison.json).

## Fresh CKB 0.207.0 transactions

| Operation | [E](e.json) cycles | [F](f.json) cycles |
| --- | ---: | ---: |
| Initialize | 3,157,344 | 3,162,410 |
| Migrate | 4,512,989 | 4,520,109 |
| Hybrid | 4,538,935 | 4,532,923 |
| Rotate both keys | 7,307,635 | 7,317,697 |
| Exercise successor | 4,586,102 | 4,529,887 |

Each isolated node committed all five transitions and rejected sixteen
controls. Both SDK modes checked the same final transactions with compact
and full reservations. A partial rotation retained three approvals and
requested the fourth. Each transaction uses a different identity from
the paired test. These totals include the two groups and all child VMs.

Follow [the existing prerequisites](../session-v3/) with the full
repository history. From the root run `research/compact-cpc/replay.sh`
to reproduce the paired comparison and the two archived runs. The
[script](replay.sh) extracts [a pinned driver](driver.rev), applies the
[harness changes](harness.patch), checks the independent and ordinary
builds and compares the public receipts. For new disposable deployments,
provide `CKB_BIN` as an absolute path and add `--fresh`. Outputs go under
`target/compact-cpc` unless `CPC_CACHE` is set.
