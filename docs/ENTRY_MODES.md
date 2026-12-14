# Native entries and interoperability with the Co-Build Lock

Use CellScript Native for new applications. A bundle can include a participant that speaks its own witness format. Determine the requirements of the deployed scripts first. A different Type ELF changes the script identity and requires a deliberate choice at creation or an authorized migration.

The [large witness extension](../research/mixed-bundle/stream/) keeps the 44-byte entry separate from an 8,193-byte signed witness. Each holder burns alone under an explicitly selected deployment.

## One request, four deployments

The request is to mint an addressed receipt and later burn it. Each path starts with a separate 1,000 CKB Cell owned by the same key. Each move has one input, one output, zero fee, unchanged capacity and an unchanged Lock within the path. Data goes from `seed` to `same receipt` to `spent`. Only the middle Cell has the selected Type. The [replay](../node/src/placement/replay.rs) resolves the actual parent, compares all of these effects and independently recovers the signer. The transaction builder fixes the data and amounts. The Type checks group presence and nonempty data for the indicated action. It does not enforce the entire fixture.

| Profile | Lock | Type entry | Physical witnesses in bytes |
| --- | --- | --- | --- |
| Reference | Original Co-Build | Original Rust demo | Message-first SighashAll at 0 and an extra, 189 + 18 |
| Native | Genesis secp256k1 | [Typed action](../src/native.cell) | `WitnessArgs.lock` and `input_type` share 0, 133 |
| Extra | Original Co-Build | [Explicit first-extra reader](../src/extra.cell) | SighashAllOnly at 0 and the raw entry at 1, 81 + 44 |
| Custom | Original Co-Build | [Message reader](../src/message.cell) | The original Lock and Type read the same message at 0, 189 + 18 |

The [generated SDK encoder](../scripts/entry.mjs) serializes `CSARGv1\0`, the 32-byte destination Type script hash and a little-endian u32 operation (1 for mint, 2 for burn). Each deployment binds its own hash. The Native wrapper reads the first group input or, for this output-only mint, the first group output. The standard Lock signs the table with only its seal zeroed. The Extra action accepts exactly one extra of length 44 with the expected magic, recipient and operation. Its original Lock signs the length-framed extra. This is a custom entry using native payload bytes. A compiler option for arbitrary placement remains open.

The [development replay](../research/mixed-bundle/) binds both explicit readers to a separate deployment. Both admission modes reproduce the full signed mint and burn with two raw slots and no generated entry fields. It preserves the original Lock and checks the external authorization independently.

## Where sharing fails

On the mint in `extra.mint.rejected[3]` the legacy Lock needs a raw SighashAllOnly record starting with `0xff000002` at absolute witness 0. The output-only native Type also resolves to position 0 and requires a canonical Molecule table there. The [preflight](../node/src/placement.rs) rejects this pair before asking for a signature. The dedicated negative control signs the raw seal and places the correct native bytes at 1. Both CKB and the independent VM reject `Outputs[0].Type` with exit 25. An SDK cannot redirect the compiled wrapper.

This check covers the four declared singleton profiles. General Recipe diagnostics should identify both consumers, the absolute position, the incompatible fields or coverage and the candidate deployment. Check every existing signature after an edit. Do not guess an encoding, silently select another contract, or split the transaction. An explicitly chosen split loses atomicity. See [#144](https://github.com/CellScript-Labs/CellScript/issues/144) and [#145](https://github.com/CellScript-Labs/CellScript/issues/145).

## Evidence and limits

Each deployment committed eight application transactions after setup. Each also rejected eight re-signed opposite actions, eight stale signatures, four re-signed wrong Type destinations and one collision. The replay verifies exact failure groups and exits and checks that Lock and Type cycles sum to the node observation. Both [first receipts](placement.json) and [repeat receipts](placement-repeat.json) rebuild the omitted code bytes from pinned ELFs.

| Path | Mint Type cycles | Burn Type cycles | Type ELF bytes | Type observed stack bytes | Type touched page bytes | Tx bytes mint / burn |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reference | 32,248 | 32,240 | 40,160 | 1,808 | 585,728 | 658 / 597 |
| Native | 5,920 | 4,900 | 2,328 | 5,760 | 16,384 | 539 / 478 |
| Extra | 8,784 | 8,796 | 3,400 | 1,824 | 12,288 | 576 / 515 |
| Custom | 10,292 | 10,308 | 4,784 | 2,496 | 16,384 | 658 / 597 |

[First group traces](placement-groups.json) and [repeat group traces](placement-repeat-groups.json) agree on every Type observation. Keys and Lock costs vary. The native Type uses 81.6% and 84.8% fewer cycles, a 94.2% smaller ELF and 3,952 additional observed stack bytes relative to the reference. These paths perform different decoding work. Changing the Lock also changes total cost. Touched pages measure distinct guest pages accessed. They do not measure peak live allocation. Each deployed code Cell reserves ELF length plus 100 CKB in the harness.

Strict ProofPlan checks report zero issues for 7 native, 15 extra and 15 custom records. Body EffectFacts have five, seven and six context reads respectively. Native witness parameters are decoded by the wrapper. Include the entry contract when computing coverage. The independent checker binds the artifact and sidecars. It makes no semantic equivalence claim.

These comparisons cover the stated singleton request. The original demo has permissive fallback behavior when decoding fails. The different signing domains and distinct Lock programs require separate authorization review. The [25 paired message cases](MESSAGES.md), [multi-party lifecycle](SIGNED_NODE.md) and [OTX extensions](OTX_EXTENSION.md) remain distinct evidence.

## Reproduce

Follow the [build prerequisites](../README.md#reproduce) including Node.js 22.18 or later. Use the [pinned node prerequisites](SIGNED_NODE.md#reproduce) for a fresh isolated deployment.

```bash
./scripts/check.sh
./scripts/node.sh --placement
```

The first command checks both saved deployments offline after building the references and generating the SDK. The second also writes fresh `placement.json` and `placement-groups.json` in the printed evidence directory. Only ephemeral local keys are used.
