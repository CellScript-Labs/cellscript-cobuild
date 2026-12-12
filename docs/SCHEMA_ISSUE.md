# Issue candidate · Bind a witness layout to a schema revision

**Status** Draft, unfiled. **Severity** High for composition. **Compiler** 1f465296, authoring v14. **Category** SDK and ProtocolBundle interoperability.

## Evidence

The [earlier Co-Build schema](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/bdb0c745a76c1aa349a0e881ad4ccdd4af286723/schemas/basic.mol) stores the seal before the message. [Commit 8043262](https://github.com/cryptape/ckb-transaction-cobuild-poc/commit/8043262d2cf58a36412a1ce174e707f49fb09d7d) reversed their order. Both SighashAll union tags are 0xff000001.

Run `./scripts/check.sh` in this project and inspect `OldLayout` in [messages.json](messages.json). Separately run the [Spore transfer corpus](https://github.com/CellScript-Labs/cellscript-spore/blob/546a940f47fac4931d7919a40962d03edca1f0b8/docs/transfers.json) and inspect `ReorderedFields`. The two projects use distinct pinned upstream programs and their own action data. The Co-Build Type demo sees no valid message for the older layout. The older Spore reference rejects the newer layout with exit 8. Both translated entries reproduce the respective verdicts.

## Proposed check

When consumers intend to share one encoded witness, require their resolved layouts to agree on the schema digest and ordered field codecs. Provide a diagnostic identifying both schema pins before building or signing the transaction. Test equal discriminators with different field orders, plus a compatible control. Evaluate existing general ABI and Recipe binding support first. This evidence demonstrates upstream version drift. It does not establish that an existing checker falsely accepted a conflicting Recipe.
