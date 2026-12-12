# Complete witness slots in ProtocolBundle and the CKB adapter

**Status** Tracked in [CellScript #144](https://github.com/CellScript-Labs/CellScript/issues/144). **Severity** High for using the SDK with these signed transactions. **Category** ProtocolBundle, Recipe and SDK signing. **Compiler** [1f465296](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8).

## Reproduce

Run `./scripts/joint.sh --saved`. Inspect [the signed transactions](joint.json), [the group replay](joint-groups.json) and the test `check_slots_before_and_after_signing` in [replay.rs](../node/src/joint/replay.rs). For a smaller example, use `original.mint.commit.tx.witnesses`. Slot 0 is 81 bytes, slot 1 is 189 bytes, slot 2 is a raw empty continuation, and slot 3 is 281 bytes.

The test feeds each slot to `ckb_types::packed::WitnessArgs::from_slice`. All 40 slots in each twelve-transaction run fail that decoding step. The [second run](joint-repeat.json) uses new signing keys and deployment identities. The independent node replay validates those same transactions including signatures. In each run the 36 nonempty slots use custom Molecule unions. The four empty continuations must remain empty.

## Where the mismatch arises

- [The bundle contract](https://github.com/CellScript-Labs/CellScript/blob/1f465296582894c0269e890a6fd05c8f9fc1e1b8/docs/CELLSCRIPT_PROTOCOL_BUNDLE.md#L70) names the three fields of `WitnessArgs`. It already tracks ABI, ownership, signing domain and commitments.
- [Materialization](https://github.com/CellScript-Labs/CellScript/blob/1f465296582894c0269e890a6fd05c8f9fc1e1b8/crates/cellscript-ckb-adapter/src/protocol_bundle.rs#L2165) constructs a `WitnessArgs` table for every slot. Wrapping the original union in a field changes the bytes. Even an empty table consumes 16 bytes.
- [Signing evidence](https://github.com/CellScript-Labs/CellScript/blob/1f465296582894c0269e890a6fd05c8f9fc1e1b8/crates/cellscript-ckb-adapter/src/protocol_bundle.rs#L1170) decodes both vectors as `WitnessArgs` and freezes type fields. This study reproduces the decoder boundary directly. It does not submit a synthetic bundle under false field claims.

The current implementation enforces its documented scope. Native Type code can read both raw unions. The host builder supplies the complete ordered vector. The experiment makes no claim of ProtocolBundle admission, signing through the SDK, Developer or Architect acceptance, or a compiler accepting an ambiguous layout.

## Proposed acceptance criteria

1. Use one explicit current slot representation with distinct variants for canonical `WitnessArgs` and complete protocol bytes. Select the representation before reading the payload. Prohibit mixed ownership of a raw slot and its supposed table fields.
2. Bind each claim to a resolved schema identity including field order, physical index, writer, readers, signing coverage and byte commitment. Preserve a missing slot, a raw empty slot and an encoded empty table as distinct values. Enforce bounded lengths and disjoint declared signing regions.
3. On materialization compare exact bytes at every position. On signing check the unchanged raw transaction and the entire ordered witness vector outside declared signing regions. Require independent authorization for any changed seal. Missing signing support must stop admission. Never use a decoding failure to select a different schema.
4. Rebuild both sets of 12 transactions in both assurance modes. Include the two [opposite layouts](SCHEMA_ISSUE.md) under the same tag, reordered writers, stale seals for each signer, and a changed extra followed by new signatures. Test disjoint positions and the existing standard table path. Exercise the same general model on another raw protocol before adopting it.

Keep signature algorithms, message semantics and historical layouts in their owning protocols. Neither protocol needs a special compiler branch.

## Frozen transport follow-up

The [two-mode transport test](https://github.com/CellScript-Labs/cellscript-ickb/tree/16551435ec9bebed369f90e1a0414162e5f5db3c/research/witness-transport) on local development revision `c4a998a86` preserved 318 slots from 127 signed transaction vectors. The corpus includes 30 raw Co-Build slots in ten individual transactions and 120 raw slots across 36 joint Spore transactions. Both modes rejected a changed byte or length against each of the 226 raw commitments. All 100 already sealed ranges across the corpus remained frozen.

This is a serialization test with two independently compiled settlement Locks as a carrier. Generating, sequencing and validating the Co-Build and Spore signatures through the SDK remains open. The [signing transcript study](ISSUE_SIGNING_DOMAINS.md) addresses message construction. The [same-tag example](SCHEMA_ISSUE.md) covers the schema compatibility problem.

## Empty and absent fields

Preserve a missing slot, a present zero-byte slot, an absent optional field and a present empty field as distinct states. The [MessageAll controls](SIGNING_COVERAGE.md#covered-bytes) change only a present empty output type to an absent one. All 24 digests change. The signing contract must identify the encoded field and all its readers even when its application payload is empty.

## Independent interpretation of an absolute position

In the [staged OTX test](OTX_EXTENSION.md), raw index 1 stays byte-identical while the first-extra position moves from index 1 to index 2. The same 181 bytes support a 32-byte projection, a full OTX interpretation and a complete-payload hash. Recompute positional relationships and validate each requested view when the candidate changes. Native transport requires none of these parsing conventions.
