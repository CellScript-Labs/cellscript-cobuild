# Co-Build Lock and Type replay on 0.40

Both the [first chain](locks.json) and the [second chain](locks-repeat.json) ran the three upstream demos and the three translated entries. Each chain committed two sets of five application transactions after a common deployment. In each set the first OTX prefix was accepted as a dry run before extension. Eleven rejection controls checked the exact source, code hash and exit 5. [Replay](../node/src/locks.rs) also tests 15 witness changes on each side in isolation. These include the original demo's permissive parse fallback and acceptance of a second valid seal after an invalid one. This behavior is unsuitable for a production wallet.

[CellScript code](../locks/src/main.cell) selects the first group witness, checks other slots, validates union and table layouts, locates the unique message, checks OTX sequence order, advances four cursors and selects each applicable segment. A [pinned process](../verifier/src/main.rs) hashes the selected message and resolved transaction material and calls the original dynamic auth library. This remains a trusted executable. The original Lock binaries are absent from the translated spends. Both paths use the same keys on disjoint funded inputs and the same external auth library and secp256k1 data. Contract identity, outpoints and signatures differ.

## Five committed transactions per row

The [first trace](locks-groups.json) and [repeat trace](locks-repeat-groups.json) include the individual groups, the signed prefix, the program identities and every VM image. The table excludes the prefix, deployment and dry runs. Byte columns are Molecule lengths. Each translated spend adds a 37-byte Code dependency for the shared adapter. The witness vector includes its framing. Payload sums only the contained bytes. Memory peaks are per VM. Parent and child stack displacements are reported separately.

| Chain | Programs | Cycles | Max cycles | Instructions | ECALL | Tx bytes | Max tx | Witness vector | Max vector | Payload | Max payload | Parent stack | Child stack | Max touched bytes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| locks | original | 28,054,342 | 6,313,744 | 13,506,052 | 309 | 4,170 | 993 | 1,597 | 430 | 1,457 | 402 | 1,588,032 | — | 2,756,608 |
| locks | cellscript | 29,071,268 | 6,503,668 | 13,512,477 | 576 | 4,355 | 1,030 | 1,597 | 430 | 1,457 | 402 | 5,040 | 1,589,392 | 2,727,936 |
| locks-repeat | original | 28,096,190 | 6,304,295 | 13,526,446 | 309 | 4,170 | 993 | 1,597 | 430 | 1,457 | 402 | 1,588,032 | — | 2,756,608 |
| locks-repeat | cellscript | 29,097,298 | 6,514,264 | 13,525,660 | 576 | 4,355 | 1,030 | 1,597 | 430 | 1,457 | 402 | 5,040 | 1,589,392 | 2,727,936 |

## First deployment

| Step | Rust cycles | CellScript cycles | Rust tx bytes | CellScript tx bytes | Witness vector bytes each |
| --- | ---: | ---: | ---: | ---: | ---: |
| mint | 6,193,315 | 6,484,937 | 952 | 989 | 324 |
| rotate | 6,313,744 | 6,503,668 | 993 | 1,030 | 408 |
| burn | 3,120,241 | 3,241,687 | 598 | 635 | 227 |
| payment | 6,119,985 | 6,401,723 | 698 | 735 | 208 |
| settlement | 6,307,057 | 6,439,253 | 929 | 966 | 430 |

The three Rust demos total 193,992 ELF bytes. The three translated entries total 25,160 bytes plus 56,680 bytes for the adapter. Each deployed Code Cell reserves 100 CKB above the file length in this trial. The common auth library occupies 140,696 bytes. Results apply to these local transactions and do not prove production equivalence.

## Reproduction

Use the [node prerequisites](SIGNED_NODE.md#reproduce) and run `./scripts/node.sh --locks`. The [adapter build](../scripts/transcript-auth.sh) extracts the pinned message library into a fresh local Cargo workspace before building with Rust 1.71.1. It checks the adapter SHA-256. Both [Locks](../locks/Cell.toml) bind its CKB data hash. The [Type-only experiment](SIGNED_NODE.md) keeps the original Locks and reports a separate cost comparison.
