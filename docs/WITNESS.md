# Witness handling and review

[Recorded layouts](witness.json) · [Executable checks](../tests/witness.rs) · [Signed transactions](SIGNED_NODE.md) · [Feedback](../CELLSCRIPT_FEEDBACK.md)

## This implementation

| Path | Position and coverage |
| --- | --- |
| Mint | Alice owns inputs 0 and 2. Slot 0 carries SighashAllOnly, slot 2 is empty. Bob's slot 1 holds the message-first SighashAll. The trailing witness is included in the ordinary digest. |
| Rotate and burn | A single message can carry actions in an order distinct from transaction order. Bind each action to the correct Script. |
| Payment | Both groups use SighashAllOnly. Absence of a Message selects a different signing domain. |
| OTX settlement | OtxStart occupies slot 0 and two Otx records follow. Each participant commits to its declared ranges and counts. The first participant takes the three CellDeps. |

Use the [wire and signing rules](SIGNED_NODE.md#what-each-signature-covers) with the exact [personalizations](ISSUE_SIGNING_DOMAINS.md), resolved Cells and u32 lengths. Treat the original demo Locks as external. Changing an extra witness with a stale seal and signing the changed payload again test different claims. The [earlier schema](SCHEMA_ISSUE.md) has the same union tag with the opposite field order. Block a shared layout that identifies only the tag.

The [shared-slot test](SCHEMA_ISSUE.md#reproduction-with-committed-transactions) binds the two mint examples and checks the layout decision before signing.

The [joint transfer](JOINT.md) uses a different vector. Slot 1 carries the Co-Build Message and the first extra carries the entire seal-first Spore witness. Two Co-Build signers cover both. The two separately stored joint deployments add 80 slots across 24 signed transactions. Their [replay](../node/src/joint/replay.rs) checks all slots independently of the original ten-transaction inventory below.

## Translation rules

1. **Freeze the reference.** Bind each operation to its upstream commit, executable hash, Script role, argument and data codecs, witness schema revision and signing procedure. Use the actual bytes read by that revision. Keep convenience projections, synthetic inputs, adapters and protocol redesigns in separate evidence sets.
2. **Locate the bytes.** Record the syscall source, group role, group index, absolute transaction index and offset. Derive each group from the complete resolved Script. Input Lock groups, input and output Type groups and the global witness vector have different index spaces. Check first, continuation, non-adjacent and extra positions where the protocol uses them. A Type reading an output-indexed witness can share an absolute slot with an input Lock.
3. **Preserve the encoding.** Treat an omitted slot, an empty byte string, an encoded empty `WitnessArgs`, an absent optional field and a present zero-length field as distinct. Use the pinned decoder, limits and extension rules. Validate sizes and offsets before each read. Preserve opaque bytes and field order. Do not infer a schema from a union tag, guess defaults or silently try an older codec.
4. **Separate claims from authorization.** Identify which Script verifies every witness claim against transaction state or a proof. Mark unchecked data as untrusted. A successful parse, matching transaction hash or valid signature by a different participant proves no ownership of the claim. Record delegated checks and their executable identities. ProofPlan and EffectFacts only cover what the compiler actually checks.
5. **Reconstruct the signing message.** For each signer record its domain, byte order, length widths, ordered fields, resolved Cells, exclusions and exact placeholder region. Preserve all other bytes, including type fields and extensions. Use the applicable upstream procedure. The [standard signing example](https://docs.nervos.org/docs/how-tos/how-to-sign-a-tx) applies to the matching standard Lock. Changing a program, dependency or transaction can require a new signature. Compare the decoded coverage and verify each signature independently in that case.
6. **Compose before signing.** For every Recipe or ProtocolBundle participant list the slot, field or byte range, writer, readers and signers. Require agreement on schema, position and shared bytes. Resolve overlaps explicitly. Block composition on an unresolved collision, an ambiguous layout or incompatible signing order. Freeze the merged transaction, fill only declared signing regions, then recheck all covered digests and signatures. Rebuild and collect affected signatures again if covered bytes change. Do not insert, reorder or pad witnesses as an implicit repair.
7. **Test the boundary.** Compare the original and translated programs on identical protocol payloads where possible. Include omitted and empty data, truncated fields, wrong lengths, shifted indices, changed continuations and extras, reordered groups and conflicting writers when applicable. Test a changed signed field with the old signature and, separately, a validly re-signed transaction to distinguish authorization failure from a business rejection. Check the failing group and numeric exit. Preserve unexpected acceptance as a finding. Never tighten the upstream rule silently.
8. **Limit the claim.** Report byte layout, digest coverage, authorization, VM verdict, exit compatibility, signed node replay and Developer / Architect admission separately. A missing test remains an open item. If native code cannot preserve a rule, exclude that path or declare and measure a pinned external verifier. File a reproducer in [the feedback register](../CELLSCRIPT_FEEDBACK.md). Escalate a general compiler defect only after isolating it from upstream drift and builder behavior. A new compiler contract gets one current representation and explicit migration evidence.

## How to review the snapshots

Run `cargo test --locked --test witness` after preparing the dependencies or use `./scripts/check.sh`. The test checks 10 committed application transactions in one saved receipt file. The 30 recorded witness slots include 10 positions at or beyond the input count. Faucet setup records are checked separately. Counts refer to saved fixtures, including both arms and shared transactions once. They do not count unique protocol operations or imply that all inputs require signatures.

[The inventory](witness.json) uses receipt paths. For each input, `lock_group_first` gives the absolute first input with that full Lock after resolving previous outputs. Each `type_groups` entry lists the absolute input and output positions sharing one complete Type Script, in order of first appearance. The `slots` array preserves absolute order. For declared `WitnessArgs` fields, a number gives payload bytes and `null` means absent. A zero means present and empty. An `opaque` slot uses the protocol's own encoding. The generic test keeps it byte-exact. Protocol-specific checks live in the linked replay. The archive includes no claim that a layout observed once is a universal size rule.

The inventory SHA-256 covers the slot count followed by each slot length and its raw bytes, in order. Counts and lengths use little-endian u64. This framing is for detecting changes to the evidence only. It never supplies a signing digest. Review the source, bindings and signature controls before changing a snapshot. The local test also distinguishes absent, empty and reordered data. A fixture mismatch alone says nothing about what CKB would accept.

The composition rules above are review requirements. This inventory checks positions, encoding and archived bytes. It does not implement a general composer, prove all reads or certify a transaction for deployment.
