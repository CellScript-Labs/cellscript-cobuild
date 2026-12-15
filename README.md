# Transaction Co-Build in CellScript

[Appending an order on 0.40](research/segment-approval-v17/) checks three signing domains and revalidates the first signature before the second order is signed.

[Two owners on 0.40](research/mixed-signing-v17/) review the same native burn before either signs. Both SDKs check the messages. A fresh Rust process restores separate sessions and matches the committed bytes.

[Earlier signed replay on 0.40](research/checked-v17/) covers 7 entries and 178 proof records in each admission mode. Both modes passed 70 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

[CPC verifier process review](research/verifier-exits-v17/) covers each member's load, exit and final seal placement, then checks pool admission for every signing path and one submission per operation. Replay is pending.

[CPC on 0.40](research/wallet-v17/) · Two new deployments checked ten signed transitions, 44 node refusals and the transfer of three approvals during key rotation.

[Collecting CPC proofs in a wallet](research/wallet-signing/) · Two generated SDKs independently reconstructed 152 signing requests and checked 44 assemblies of ten local transactions.

[Wallet review of CPC policies](research/policy-sdk/) · Two local deployments with ten signed transactions, 22 approval ranges and 44 node refusals.

[CPC Lock reservations](research/explicit-fields/) · Reconstruct both rotations with explicit signing fields and check the wallet and member intervals.

[Signing checkpoints](research/checkpoint-review/) · Two fresh CPC deployments covered 136 checkpoints. Both SDKs recomputed the ordered approval commitments and the packed transaction at each stage.

[Reviewing a CPC rotation](research/extension-review/) · Two SDKs reconstructed 64 rotation requests. Three approvals carried over, the changed fourth reservation required fresh approval and the wallet signed last.

[OTX approval before settlement](research/segment-approval/) · Both SDKs checked the signed prefix before the second signer and again on the final transaction.

[Resolved CPC wallet](research/resolved-wallet/) · Both SDKs reproduced the wallet approvals on ten transactions across two isolated deployments.

[Proof-dependent CPC calls](research/branch-review/) · Two deployments selected different callers for zero and signed proofs with the same digest. The Rust adapter rejected all 152 wrong-path probes.

[Checked Type execution](research/execution-review/) · 196 observed CPC digest calls across two development chains, including restored sessions.

[SDK checks before and after signing](research/checked-dispatch/) · Two CPC trials compare 44 signed reviews with the final Type executions.

[CPC signer preflight](research/preflight-cpc/) · Two new deployments check the actual verifier and next owner before each signing request.

[CPC signature layout](research/compact-cpc/) · One checked helper dispatches both algorithms. Ten byte-matched CKB-VM cases save 5,773 to 29,184 cycles each. Two isolated deployments exercise the new parent.

[Direct approval](research/direct-approval/) and [variable-length DER](research/direct-approval/der/) · Four isolated deployments verify raw Schnorr messages and two valid ECDSA signature lengths. The two wallet requests cover the final witness after resizing.

[Three-party approval](research/framed-approval/) · A one-byte reservation grows into an external signature. Two wallets then sign in parallel. The [CPC follow-up](research/framed-approval/cpc/) checks algorithm rotation with the same compiler and signing session version.

[Interleaved signing frames](research/interleaved-frames/) · Two deployments check an empty read between two nonempty witness ranges. The Type groups and generated SDK agree on all six signed transactions.

[Bound CPC builders](research/bound-builder/) · Recheck each operation against the manifest, deployed Type and current unsigned transaction, including partial rotations.

[Typed signing arguments](research/typed-arguments/) · Two fresh deployments reject a changed signing domain even when its padded digest stays identical.

[Appending a second signed segment](research/segment-coverage/) · The checker reconstructs all three Co-Build modes and rejects a changed seal even when its message digest stays fixed.

**Native reimplementation with semantic equivalence.** The [signed entry comparison](docs/ENTRY_MODES.md) exercises a typed native action, an explicit extra witness and shared Co-Build bytes. It includes a real same-slot conflict. Native is the default for new designs. Interoperability follows the requirements of the deployed scripts.

[Cryptographic Policy Cell rotations](research/signing-stages/cpc/) · Six local CKB deployments follow one policy each through ECDSA, Schnorr, hybrid authorization and joint key replacement. Thirty signed transitions committed. The node and VM agree on all 96 refusal cases. During joint rotation a partial preparation retains three verified approvals and reissues the fourth request. One-byte reservations and full-width placeholders reproduce identical signed bytes.

[Three-party signing](research/signing-stages/) · Two independent local deployments reproduce an approval followed by two parallel wallet requests. Both assurance modes agree on four committed transactions and the node rejects twelve controls.

[Default-domain measurements](research/signing-transcript/#default-domain-specialization) · All 62 matched operations emit the same ELF and incur the same guest costs as the ordinary gather. The 90 other records remain unchanged.

[Native signing transcripts](research/signing-transcript/) · 98 historical message digests and 54 control vectors agree across the native VM, Rust and generated TypeScript. A new signed receipt exercises a personalized commitment to an 8,193-byte extra alongside an ordinary wallet signature.

[Retained policy helper](research/mixed-bundle/policy/retained/) · The 0.40 compiler admits witness counting and hashing in one shared private function. Three signed variants compare independent checks, shared-slot dispatch and Type group costs. [Nine signed refusals](research/mixed-bundle/policy/retained/#simultaneous-failures-on-a-signed-rotation) separate missing material from missing action records.

[Two Type groups in one CSPOL slot](research/mixed-bundle/policy/) · A single signer burns one receipt and mints another with a 255-byte WitnessArgs and 8,193 bytes of separate material. Two local deployments cover six signed moves, ten refusals and a same-layout interface change.

[Signed 8,193-byte material](research/mixed-bundle/stream/) · A standard wallet and an original Co-Build Lock each mint and redeem a digest receipt using one input. Two compiler pins, four signed moves per pin and sixteen negative controls per pin separate signature coverage from Type validation. Both assurance modes reproduce the 0.40 deployment.

[Two ProtocolBundle modes](research/mixed-bundle/) reproduce a signed mint and burn using the original Co-Build Lock with a custom CellScript Type. Both read the same physical witness. The transaction has no WitnessArgs or native entry payload.

[A mixed two-owner burn](docs/MIXED_INPUT.md) spends a receipt with the original Lock and native Type in one transaction. Reversing the same live inputs and signing again reproduces a Type failure at witness 0. [Two further deployments](docs/MIXED_INPUT.md#can-each-owner-spend-alone) test each receipt alone. Only the standard Lock holder can spend alone under the tested signing rules.

**Experimental research.** The message-first Type demo agrees with the pinned Rust program on all 25 paired exits. Both Type programs completed the same two-party signed lifecycle on a pinned local CKB node. Do not use these artifacts to control funds.

[Function stack study](research/function-frames/) · The same Co-Build message Type source uses 2,496 peak stack bytes on the development candidate, down from 4,704 on the control. All 25 primary exits agree.

| Reference | Identity |
| --- | --- |
| Original project | [cryptape/ckb-transaction-cobuild-poc](https://github.com/cryptape/ckb-transaction-cobuild-poc) at [`e29514f9b1206b40f2bbc7b97e86c6f35373b0b0`](https://github.com/cryptape/ckb-transaction-cobuild-poc/tree/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) |
| Original authors | Cryptape, including xjd, Mohanson and Quake Wang · [Full upstream history](https://github.com/cryptape/ckb-transaction-cobuild-poc/commits/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) |
| Upstream license | No repository-wide license found at this pin |
| New implementation | [MIT](LICENSE) · [Attribution and scope](NOTICE.md) |
| Compiler | [CellScript `3a591203`](https://github.com/CellScript-Labs/CellScript/commit/3a591203b1dd66e632439035bbca6881fe8bfe58), Edition 2027, authoring v16 |

## Maintainer Invitation

This repository is an independent CellScript implementation of the original protocol, developed as part of the CellScript Grand Translation Programme.

We warmly invite the original authors and maintainers to claim this implementation, contribute to its development, or take over its long-term maintenance. Should the original team wish to adopt the project, we would be happy to arrange maintainer access, hand over maintenance responsibilities and, where mutually agreed, transfer the repository to their preferred GitHub organisation.

We would also be happy to continue supporting the implementation through improvements to CellScript, its compiler and associated developer tools.

Until such an arrangement is established, this repository remains an independent research implementation. It does not imply endorsement by or affiliation with the original protocol team.

## What runs today

The default build uses 0.40 and the same compiler revision as [Spore](spore.rev). Both joint deployments now require the same Spore failure codes for all four combinations. [The signing tests](node/src/receipts.rs) reject a missing first-range OTX signature record, and [the mixed replay](node/src/placement/mixed/replay.rs) requires the single-owner dry run.

[Witness handling and review](docs/WITNESS.md) · [Recorded layouts](docs/witness.json)

The custom Type entry reads complete message-first Co-Build witnesses, selects actions by Script hash and checks MINT and BURN. The earlier nine-case experiment exercises a single extracted action separately.

[Type demo](src/message.cell) · [Paired replay](docs/MESSAGES.md) · [Original entry](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-type-demo/src/entry.rs) · [Evidence and limits](docs/EQUIVALENCE.md) · [CellScript feedback](CELLSCRIPT_FEEDBACK.md)

The [signed node study](docs/SIGNED_NODE.md) covers two signers, separated inputs from the same group, two simultaneous Type groups and two ordered partial transactions. [Saved receipts](docs/signed.json) include full negative transactions and omit the five deployed program bodies. CI reconstructs those from the pins, recovers signatures and re-executes the spending transactions in CKB-VM.

The [complete demo comparison](docs/LOCKS.md) replaces both Locks and the Type together. Two independent deployments record the signed flows, rejection controls, byte counts, peak stack, guest memory and per-process costs. The [CellScript Locks](locks/src/main.cell) select the transcript. A pinned [adapter](verifier/src/main.rs) hashes resolved inputs and verifies the seals with upstream auth. The demo retains permissive fallbacks and is unsuitable for securing funds.

The [joint Spore study](docs/JOINT.md) combines both message revisions in separately signed transactions for all four Type combinations. Two local deployments committed 24 application transactions. The original Locks remain in use. The [witness study](docs/ISSUE_RAW_WITNESSES.md) tracks [#144](https://github.com/CellScript-Labs/CellScript/issues/144). The [signing study](docs/ISSUE_SIGNING_DOMAINS.md) tracks [#145](https://github.com/CellScript-Labs/CellScript/issues/145) with 54 hash vectors. Use `./scripts/joint.sh --saved` with the additional Rust 1.74.0 target described in that study.

The [ten-project signing inventory](docs/SIGNING_COVERAGE.md) checks 126 Lock groups from 91 recorded transactions. It separates shared signing digests from signer identity and checks which witness edits change each MessageAll digest.

The [staged OTX replay](docs/OTX_EXTENSION.md) verifies a signed first range before a second participant extends the transaction. Both original OTX signatures verify on the final transaction.

## Reproduce

On Linux x86-64, install Node.js 22.18 or later, Git, Bash, Rust via rustup, curl, xz, tar and LLVM tools and standard build tools. The first run needs network access.

```bash
rustup toolchain install 1.97.1 --profile minimal
rustup toolchain install 1.71.1 --profile minimal --target riscv64imac-unknown-none-elf
./scripts/check.sh
./scripts/upstream.sh
```

The script prepares pinned source dependencies locally and runs locked Cargo builds and tests. No sibling CellScript checkout is required. The build writes RISC-V ELF, metadata, lowering records and source maps to `target/artifacts` and passes all four to the independent checker. The Type test compares `target/messages.json` with [the paired results](docs/messages.json). The earlier replay writes `target/measurements.json` and checks it against the [recorded rows](docs/measurements.json). The upstream script runs the original five tests first with the Rust Type and then with the translated Type. Only one of these tests targets the Type. To include transactions on a fresh chain, follow the [node instructions](docs/SIGNED_NODE.md#reproduce). See [handover notes](docs/HANDOVER.md) before changing a pin.
