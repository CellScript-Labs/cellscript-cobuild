# CPC rotation with independent variable-length approvals

The [policy Type](policy/src/main.cell) keeps the unanimous transition
rules of [the fixed-width study](../compact-cpc). The proof encoding and
verifier have changed. This is an independent native experiment with
a new deployment and Type identity. It cannot spend the original
policy Cells. Migration would need authorization under their old rules.

Each ECDSA writer owns a little-endian u32 length and its entire payload.
That payload contains the compressed 33-byte key and a canonical low-S
DER signature of 8 to 71 bytes. Each Schnorr writer still supplies a
32-byte x-only key followed by a 64-byte BIP340 signature. The parent
checks the layout, key identities and predecessor/successor rules.
It binds the [external verifier](verifier/src/main.rs) by its immutable
CKB data hash. The child receives four hexadecimal arguments in order.
They carry the selector, proof payload without the length, exact digest
and expected 20-byte key identity.

The CPC prehash remains BLAKE2b-256 personalized with `cs-cpc-auth-v1`
over the Type hash and complete raw transaction. The secp256k1 spending
Lock signs the final extra, including its length and all proof headers.
The host uses libsecp256k1. The child uses k256. The independent checker
covers the parent and its invocation contract. The external code and
the actual signature decisions require their own review and execution.

## Two local CKB 0.207.0 deployments

The [driver](driver.patch) varies the signing library's additional nonce
input within 128 attempts to exercise two genuine DER lengths. The old
ECDSA key supplies a 70-byte signature and the new key supplies 71.
The four approvals at rotation occupy 107, 96, 108 and 96 bytes.
The 407-byte lock becomes a 427-byte extra after WitnessArgs framing.
Each run uses new keys and funding. Both generated builders reconstruct
the message and wallet descriptor. Each preparation uses its own
artifact and builder binding.

| Step | Extra bytes | [A](a.json) cycles | [B](b.json) cycles |
| --- | ---: | ---: | ---: |
| initialize | 127 | 5,708,141 | 5,678,897 |
| migrate | 223 | 9,258,050 | 9,258,695 |
| hybrid | 223 | 9,236,527 | 9,248,920 |
| rotate | 427 | 16,713,722 | 16,775,491 |
| exercise | 224 | 9,218,720 | 9,252,952 |

The [checks](check.mjs) enforce the [per-step budgets](budgets.json)
and reconcile all group totals, including synchronous syscalls, scheduler
and loading costs. The parent occupies 23,600 ELF bytes with a peak stack
of 17,760 and 45,056 touched guest bytes. Each verifier image occupies
100,896 ELF bytes. The receipts retain per-image instructions, cycles,
stack, touched memory and hashes. The fixed-width study uses another
external verifier and different transactions. These totals cannot isolate
the cost of framing.

The application checks one-byte and maximum-width reservations in each
assurance mode. Both produce identical signed bytes. A partial rotation
keeps three approvals under an authorized reservation edit, reissues
the fourth request and obtains the wallet signature last. Each failed
submission leaves the candidate unchanged. Reversing submission order
for independent responses and resuming serialized state reproduce the
same transaction.

Both nodes refused all 22 controls per run. Invalid length headers,
including the second variable field, fail in the parent with 47.
Shortening the DER by one byte and fixing the framing reaches the
verifier and fails with 48. Missing, swapped and replayed approvals
also fail. The stale wallet fails at its Lock with -31. Changed
policy version, revision and downgrade fail with 43, 44 and 45.
For Type controls the wallet signed the edited transaction again.

## Reproducibility

Use the [signing study prerequisites](../session-v3/) with full Git
history, Node 22, Rust 1.97.1 and the `riscv64imac-unknown-none-elf`
target. Run `research/framed-cpc/replay.sh` from the repository root.
It extracts the [driver](driver.rev), [compiler](compiler.rev) and SDK
pins, rebuilds the lockfile-pinned child and both parent projections,
reconstructs the transactions and compares the complete receipts.
The archived replay needs no running node. Set `CKB_BIN` to the pinned
integration binary and add `--fresh` to use disposable local chains.
Results are written under `target/framed-cpc` or `CPC_CACHE`.
