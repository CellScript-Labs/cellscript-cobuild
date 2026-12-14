# The same two inputs in both orders

A single burn can spend a Cell bearing the original Co-Build Lock and an unmodified native CellScript Type. It needs another input in this specific construction. The native entry and the legacy seal must have compatible physical positions, and both owners must approve the planned transaction.

The [signed transactions](mixed.json) and [independent traces](mixed-groups.json) use local CKB 0.207.0, the pinned upstream PoC Lock and the [same typed entry](../src/native.cell) as the [singleton study](ENTRY_MODES.md). The Type ELF SHA-256 is `93966f73147615702565578163f0a6279cc0cf0ea818298366fd42e096636596`. No changes to the wrapper, deployed Lock format or CKB are needed for this case.

## Resolved positions

Alice controls the legacy Lock and Bob controls a standard secp256k1 Lock with a different key. Alice spends a 1,000 CKB input. Output 0 is 200 CKB of untyped change for Alice. Output 1 is a 400 CKB receipt for Bob. Output 2 is a 400 CKB receipt for Alice. Both receipts have the same Type and data. The two recipients later spend their receipts together, each retaining 400 CKB under their own Lock. Fees are zero.

| Operation | Witness 0 | Witness 1 | Witness 2 | Native Type head |
| --- | --- | --- | --- | --- |
| Mint | Alice's raw seal | 64-byte WitnessArgs with MINT | Absent | First typed output at 1 |
| Burn | Bob's standard seal and BURN | Alice's raw seal | 44-byte BURN copy | First typed input at 0 |
| Reversed burn | Alice's raw seal | Bob's standard seal and BURN | 44-byte BURN copy | First typed input at 0, conflict |

Alice's receipt is a real shared input. The Type executes for both receipts as a group. Bob's first input provides the required native field. The original Lock reads its own group head at 1. The two inputs are consumed atomically. The mint creates the example state and the burn tests spending it. There is no intermediate conversion transaction.

The [preflight](../node/src/placement/mixed.rs) resolves the actual OutPoints and group heads before signing. It rejects the reversed plan. A negative dry run deliberately signs that order anew with both keys. [Independent recovery](../node/src/placement/mixed/replay.rs) validates both signatures, then the VM reproduces the node's `Inputs[0].Type` failure with exit 25. The first typed input is present, so the decoder cannot use a different witness.

## Can each owner spend alone?

**Bob can redeem alone. Alice's tested raw-seal spend fails.** Before signing
the mint, the [placement check](../node/src/placement.rs) treats each proposed
receipt as the only input of its future burn. The [mixed harness](../node/src/placement/mixed.rs)
expects a conflict for output 2. It deliberately mints both outputs on the
disposable chain to test that prediction. An application promising independent
redemption should decline this output combination before issuance.

| Signed burn from the same mint | Witness 0 | Witness 1 | Result on both deployments |
| --- | --- | --- | --- |
| Bob alone, output 1, 478 bytes | Standard seal and BURN table | Absent | Accepted in dry run |
| Alice alone, output 2, 535 bytes | Raw seal, 81 bytes | BURN table, 64 bytes | Dry run rejected at `Inputs[0].Type` with exit 25 |
| Both, Bob first, 851 bytes | Standard seal and BURN table | Raw seal | Committed with a third, shared extra |

Both single-input trials return the original 400 CKB to the same Lock with
zero fee. They run before the joint spend while both outputs are live.
The [first deployment](mixed-solo.json) and [second deployment](mixed-solo-repeat.json)
use different keys and the same deployed code hashes. The [first replay](mixed-solo-groups.json)
and [second replay](mixed-solo-repeat-groups.json) recover the signers from
resolved inputs, verify the two full transactions in CKB-VM and match the
node results. Bob's solo dry runs used 1,727,157 and 1,707,014 cycles.

Alice signed the entire extra containing a valid table addressed to this
Type. The wrapper still selects her first group input, where the raw seal
occupies the complete slot. The two-owner order solves this instance only.
The experiment covers the specified signing path and makes no claim about
every possible transaction under the demo Lock. For an independent spend,
the [explicit extra or custom reader](ENTRY_MODES.md) worked in separate
single-owner deployments. They have different Type identities and cannot
relocate this existing entry.

## Authorization boundary

The old Lock signs the raw transaction hash, resolved inputs with their data and the extra witness under its own domain and u32 framing. The standard Lock signs its zeroed-seal table and extras with u64 lengths after the raw transaction hash. In the burn both signatures cover the same extra. Only Bob signs the native table directly. The builder and replay check that the copy matches the native action. The Type alone does not check this equality. A protocol requiring this guarantee on chain needs an explicit contract check. Preserve independent transcript definitions and bind each signer to the selected positions before dispatch.

The [original Lock demo](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-lock-demo/src/entry.rs) has permissive parse fallback. These successes use the real signature-verifying branch, as checked by stale-signature controls. They imply no general security or production claim.

| Node result | Group | Exit |
| --- | --- | ---: |
| Edited mint extra | Alice's Lock | 5 |
| Stale raw seal during burn | Alice's Lock | 5 |
| Standard table signed for a different extra | Bob's Lock | -31 |
| Both sign MINT during burn | Native Type | 5 |
| Both sign the reversed burn | Native Type | 25 |
| Alice spends the raw receipt alone | Native Type | 25 |

| Committed operation | Tx bytes | Co-Build Lock cycles | Standard Lock cycles | Native Type cycles | Total cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mint | 886 | 3,062,724 | — | 5,875 | 3,068,599 |
| Burn | 851 | 3,064,292 | 1,726,439 | 4,900 | 4,795,631 |

## Recipe and ProtocolBundle

[Developer and Architect replay](../research/mixed-bundle/README.md) reconstructs both signed transactions byte for byte using the development build. Both modes reject the reversed pair when the application supplies the resolved entry claim. External Locks remain outside the CellScript artifact count.

## Reproduce

Run `./scripts/check.sh` to replay the saved cases or `./scripts/node.sh --mixed` to create new local keys and a fresh deployment. See [prerequisites](SIGNED_NODE.md#reproduce). Both runs check the transaction contents, reconstruct the digests from actual inputs, execute all groups and compare the node results with CKB-VM.

**Composition rule.** Choose input and output order only under the protocol's ordering rules and before signatures. Re-evaluate every resolved index and existing authorization after any change. This example requires Bob's cooperation. A standalone Alice input cannot supply both formats under this placement contract. Preserve that limitation when assessing spendability before creating a Cell. Use an explicitly compatible entry where available or reject the proposed composition.
