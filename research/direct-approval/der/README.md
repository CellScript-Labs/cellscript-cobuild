# Two valid signature lengths for a single approval policy

The [Type](approval/src/main.cell) and [child](verifier/src/main.rs)
share the issuance and retirement rules of the [direct study](../).
They use a compressed 33-byte secp256k1 key in the Type args, a different
code hash and a different message. These policies are independently
deployed. Neither accepts the other's signatures.

The approval replaces the direct prefix with ASCII `cs-der-v1`, keeps
the same three framed raw reads and trailing byte 33, and applies
BLAKE2b-256 with personalization `ckb-default-hash` exactly once.
The child verifies the digest with ECDSA. It requires canonical DER and
low S. The parent binds the zero-argument verifier to CellDep two by
hash. The independent checker covers that invocation. The verifier's
internal implementation remains a separate trust dependency.

The [application](driver.patch) admits a one-byte reservation and
a final length between 8 and 71 bytes. For the two fixture signatures
it varies the signing library's extra nonce input, with a limit of 128
attempts, to select widths 70 and 71. This is a test condition. The
ordinary signer can return any valid low-S DER encoding within the
bound. A width in the permitted range still needs signature verification.
The driver rejects seven and 72 bytes at session submission. On each
node a one-byte truncation inside the admitted range reached the Type
and failed with code 23. Both wallets had signed the shortened witness.

## Isolated CKB 0.207.0

| Run | DER bytes | Final extra bytes | Mint cycles | Type group cycles | Burn cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| [A](a.json) | 70 | 90 | 7,389,113 | 3,947,120 | 1,725,307 |
| [B](b.json) | 71 | 91 | 7,409,334 | 3,943,654 | 1,729,820 |

Both Type groups spent 14,417 instruction cycles and 101,672 synchronous
syscall cycles in the parent, plus 27,431 scheduling and loading cycles.
The child used 3,803,365 and 3,799,898 instruction cycles with 235 and
236 synchronous syscall cycles respectively. Both deployments used the
same 3,848-byte parent and 107,008-byte child, with separate stack peaks
of 7,088 and 19,600 bytes and touched guest pages covering 16,384 and
667,648 bytes. Distinct keys, inputs and signatures preclude attributing
the entire cost difference to a one-byte length change.

Each run committed issuance and burn and refused nine controls. A
double hash, skipped empty frame, wrong approval key and truncated
signature each failed at output zero's Type. The two stale wallet
signatures failed at their own Locks with -31. The three missing
wallet signatures, including the burn, failed at -11. Both SDK modes
[check](check.mjs) the ordered reads and resulting descriptors and
messages for all three signers.

Use the [same prerequisites](../#reproduction) and run
`research/direct-approval/der/replay.sh` from the repository root.
Add `--fresh` with the pinned `CKB_BIN` to generate both lengths on
separate disposable chains. The default output directory is
`target/der-approval`. Archived replay does not contact a node.
