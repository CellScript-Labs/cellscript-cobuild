# Three participants and an interleaved approval

The [policy](approval/src/main.cell) uses a new native approval message.
Two ordinary CKB wallets keep their standard signing procedure. Each
[run](replay.sh) uses three independent keys, one receipt, two standard
Lock groups on issuance and a holder-only burn. It uses the exact
[upstream authentication binary](../signing-stages/fiber.rev) and
algorithm 0 through the declared four-argument verifier interface.

## What each party signs

The approver signs first. BLAKE2b-256 with personalization
`cs-approval-v2` receives the following bytes in order.

1. A u32 length of four followed by the first four bytes of the raw transaction.
2. A u64 zero for a present empty read.
3. A u64 length followed by the remainder of the raw transaction.

All length words are little-endian. The guest reads the raw transaction
directly from the packed transaction. The host independently constructs
the same message from the raw Molecule entity. Each approval is bound
to the checked operation in the builder admitted for the selected
transaction, Type Script, executable, interface and assurance mode.
The approval leaves witness selection to the wallets and validator.
It uses a different message from [the earlier study](../signing-stages/).
An existing approval cannot be carried over to this domain.

The approver replaces a one-byte reservation with a 65-byte recoverable
signature. The extra witness grows from 21 to 85 bytes. Each ordinary
wallet hashes its transaction hash, normalized first witness and final
extra witness with standard length framing. Both requests become ready
together. The driver completes them in reverse order and reimports the
responses after each round. It also checks the other valid order and
refuses replay before the prerequisite approval.

Each [SDK review](check.mjs) uses the final signed bytes for all three
participants. Changing a byte in the last seal changes the wallet
messages and leaves the approval message unchanged. Developer and
Architect check the same ordered messages, descriptors and final bytes.

## Isolated CKB 0.207.0 runs

| Run | Mint cycles | Type including external verifier | Burn cycles | Burn Type |
| --- | ---: | ---: | ---: | ---: |
| [A](a.json) | 4,851,058 | 1,444,839 | 1,720,027 | 8,791 |
| [B](b.json) | 4,904,052 | 1,457,440 | 1,706,958 | 8,791 |

The 15,592-byte parent used 10,704 bytes of guest stack on mint. The
150,904-byte authentication program used 9,712 bytes of guest stack.
The receipts separate per-image resources, VM cycles and scheduler costs.
Do not sum the two stack high-water marks into a memory peak.

Both nodes rejected seven controls each. Empty wallet signatures failed
at their own Lock with exit -11, including an unsigned burn. Stale wallet
signatures failed at the corresponding Lock with exit -31. The wrong
approver and the correct approver signing a message without the empty
read both failed at the output Type with exit 1. For the latter case
the driver recovers all three correct keys under the alternate encoding,
re-signs both wallets over the actual changed witness and checks that
restoring the three signatures restores the accepted transaction exactly.

The fixture tests issuance and retirement in one native application.
It does not grant spending authority to an unsigned application request
or change any deployed Lock's message. Use new approvals for a changed
domain or framing. Production use requires a separate review.

## Reproduction

Use a full checkout containing [the pinned driver](driver.rev), Rust
1.97.1, Node 22.18 or newer and [the pinned node](../../node/ckb.rev).
The script applies [the changes](driver.patch) in a temporary checkout
and builds from [the current study's compiler pin](compiler.rev).
Set `CELLSCRIPT_REPO`, `CKB_SDK_REPO` and `FIBER_REPO` to local Git
sources to avoid fetching those repositories. The first command checks
the two signed archives byte for byte. The second runs two new isolated
deployments and retains their receipts under `APPROVAL_CACHE` or
`target/framed-approval`.

```sh
research/framed-approval/replay.sh
CKB_BIN=/path/to/ckb research/framed-approval/replay.sh --fresh
```
