# Direct Schnorr approval with two ordinary wallets

These are new experiments with an independent approval protocol. Each
[receipt](approval/src/main.cell) has a designated approver and a holder.
Issuance needs the approver and two distinct wallet groups. The holder
can burn it alone. These experiments give no authority over existing
Co-Build Cells. The [variable-width study](der/) uses a different key,
message, seal encoding and executable.

## What is signed

On mint, global output zero must have the current Type Script and the
output group must be a singleton. The parent requires two inputs and
three witnesses. The [child](verifier/src/main.rs) accepts no argv,
loads the packed transaction with a 4,096-byte bound, takes its x-only
key from that output's Type args and verifies a 64-byte BIP340 signature
from witness two. Both optional Type fields in that WitnessArgs must be
absent. The approval message consists of these bytes in order.

1. ASCII `cs-direct-v1`.
2. A little-endian u32 equal to four and the first four bytes of the raw
   transaction.
3. A little-endian u64 zero for a present empty read.
4. The remaining raw transaction length as a little-endian u64 and those
   remaining bytes.
5. A single exclamation mark, byte 33.

The 624-byte message goes directly to libsecp256k1 on the host and
`k256::schnorr::VerifyingKey::verify_raw` in the guest. Each performs
BIP340's own hashing. No application prehash is inserted. The raw
transaction binds inputs, outputs, dependencies and the Type key. It
excludes witnesses. The application supplies the plan, network context
and signer identity. The independent checker verifies the parent's
declared child invocation. It cannot establish the child's internal
cryptography. Both the host and parent check the pinned verifier hash.

One reserved byte expands to 64 and the extra grows from 21 to 84.
Each wallet covers the transaction hash, its own normalized first
witness and the entire final extra with CKB length framing. The session
checks both wallet response orders, resume, duplicate or altered replies
and dependency cycles. Both SDK modes run [the same checks](check.mjs)
on the final signed bytes. There is no compiler-emitted packed hash site
for the child. The application verifies each response and checks the
final transaction against the resolved deployment in CKB-VM.

## Isolated CKB 0.207.0

| Run | Mint cycles | Type group cycles | Burn cycles |
| --- | ---: | ---: | ---: |
| [A](a.json) | 7,032,995 | 3,624,247 | 1,712,176 |
| [B](b.json) | 7,084,074 | 3,624,247 | 1,717,151 |

Both mint Type groups recorded the following costs and another 23,642
scheduler and loading cycles. The stacks belong to distinct VMs.

| Image | ELF bytes | Guest stack bytes | Touched page bytes | Instruction cycles | Synchronous syscall cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Parent | 3,848 | 7,088 | 16,384 | 14,417 | 101,672 |
| Child | 91,848 | 18,560 | 655,360 | 3,484,282 | 234 |

Each node refused eight controls. Signing the CKB digest of the same
message, omitting the empty frame or using another key reached output
zero's Type and returned 23 with correctly re-signed wallets. Each wallet
rejected a stale seal at -31 and an empty signature at -11. The unsigned
burn also failed at -11. Archived replay repeats VM verification and
compares public receipts without adding new node observations.

## Reproduction

Use Rust 1.97.1 with the `riscv64imac-unknown-none-elf` target, Node 22,
Git, patch, sha256sum and the repository prerequisites. From the root run
`research/direct-approval/replay.sh`. The script builds the child under
the pinned lock, checks the data hash, restores the [driver](driver.rev)
with [these changes](driver.patch) and builds the [compiler](compiler.rev).
It verifies both receipts, their groups and the generated builders.
For new disposable deployments set `CKB_BIN` to the [pinned integration
binary](../../node/ckb.rev) and add `--fresh`. Public receipts appear in
`target/direct-approval/fresh-{a,b}.json`. Keys remain ephemeral.
