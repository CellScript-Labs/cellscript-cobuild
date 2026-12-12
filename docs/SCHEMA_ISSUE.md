# Issue candidate · Bind a witness layout to a schema revision

**Status** Draft, unfiled. **Severity** High for composition. **Compiler** 1f465296, authoring v14. **Category** SDK and ProtocolBundle interoperability.

## Evidence

The [earlier Co-Build schema](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/bdb0c745a76c1aa349a0e881ad4ccdd4af286723/schemas/basic.mol) stores the seal before the message. [Commit 8043262](https://github.com/cryptape/ckb-transaction-cobuild-poc/commit/8043262d2cf58a36412a1ce174e707f49fb09d7d) reversed their order. Both SighashAll union tags are 0xff000001.

Run `./scripts/check.sh` in this project and inspect `OldLayout` in [messages.json](messages.json). Separately run the [Spore transfer corpus](https://github.com/CellScript-Labs/cellscript-spore/blob/546a940f47fac4931d7919a40962d03edca1f0b8/docs/transfers.json) and inspect `ReorderedFields`. The two projects use distinct pinned upstream programs and their own action data. The Co-Build Type demo sees no valid message for the older layout. The older Spore reference rejects the newer layout with exit 8. Both translated entries reproduce the respective verdicts.

## Proposed check

When consumers intend to share one encoded witness, require their resolved layouts to agree on the schema digest and ordered field codecs. Provide a diagnostic identifying both schema pins before building or signing the transaction. Test equal discriminators with different field orders, plus a compatible control. Evaluate existing general ABI and Recipe binding support first. This evidence demonstrates upstream version drift. It does not establish that an existing checker falsely accepted a conflicting Recipe.

## Reproduction with committed transactions

Run `cargo test --locked --test witness_sharing` after dependency preparation. The [test](../tests/witness_sharing.rs) compares two recorded mint witnesses from absolute slot 1. It uses the [Spore trial](../NOTICE.md) and [this project's receipt](signed.json).

| Consumer | Inputs | Slot 1 | Tag | Field order | Message bytes | Seal payload bytes |
| --- | ---: | --- | --- | --- | ---: | ---: |
| Spore | 1 | Extra | 0xff000001 | Seal then Message | 261 | 0 |
| Co-Build | 3 | Bob's first group input | 0xff000001 | Message then Seal | 104 | 65 |

Both pass their declared outer layout. Each fails the other's. A local policy admits one whole-slot writer and one matching reader, rejects a second writer, a shifted position, a schema change even with identical bytes, or a different payload even under the same layout. It also rejects all 470 proper prefixes across the two fixtures. The outer framing check does not validate nested actions or signatures. The references were executed on separate transactions. No shared transaction or compiler-side composition guarantee is inferred.

## Joint execution with separate slots

The [four-way signed trial](JOINT.md) places the two messages at different absolute positions in the same transaction. Each pinned parser selects exactly one. The two-owner Locks cover the extra Spore bytes in their signing digest. Both original and translated Types execute on the same signed transaction in each mixed trial. The [adapter limitation](ISSUE_RAW_WITNESSES.md) remains open. The earlier two-mint test still addresses whole-slot conflicts separately.
