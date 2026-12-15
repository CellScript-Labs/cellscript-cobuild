# A Spore transfer with a separate Co-Build receipt

**Result.** Both pinned message layouts work in the same transaction when they occupy different slots. The two signers covered both messages. All four combinations of the original and translated Types committed a mint, transfer and burn on a disposable CKB 0.207.0 integration chain.

[Transactions](joint.json) · [Measurements](joint-groups.json) · [Builder](../node/src/joint.rs) · [Independent replay](../node/src/joint/replay.rs) · [SDK limitation](ISSUE_RAW_WITNESSES.md)

## What the participants sign

Alice and Bob each control one Lock group. Both use the [original demo Lock](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-lock-demo/src/entry.rs), the pinned auth library and genesis secp data. The translation changes only the two Types. A single deployment funds four disjoint input sets with identical capacities, data and owners. Every trial consumes the preceding outputs.

1. Mint a Spore at output 1 for Bob. Alice receives a receipt at output 0. The Spore ID binds the packed first input and absolute output index. Different funding outpoints give each trial its own ID.
2. Transfer the Spore to Alice with unchanged data. Destroy Alice's receipt and create a replacement for Bob. This step runs two Co-Build Type groups and one Spore Type group.
3. Burn the Spore and the second receipt in one transaction. Return untyped outputs to their respective owners. Bob now signs first.

Each receipt carries the 32-byte Spore ID. The builder reconstructs and compares this relationship, and both signers commit to it. The demo Type checks only its matching action, group shape and nonempty data. **The Types do not independently enforce the cross-protocol relationship.** This experiment cannot establish an on-chain ownership certificate or a sale.

## Two layouts with one tag

Both layouts use `0xff000001`. The [newer reader](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/lib.rs#L74) sees one message-first record at the second Lock group's first input. [Spore](https://github.com/CellScript-Labs/cellscript-spore/blob/ad560a5eeb8663a24db280c5b1094aaebbf65aac/docs/TRANSFERS.md) sees one seal-first record at the first extra witness. Both scan the vector. The [pre-signing check](../node/src/framing.rs) requires distinct writers and exact reader positions, codecs and payloads. The two readers reject each other's framing on these fixtures.

| Step | Raw witness lengths in absolute order | Message-first index | Seal-first index | Packed transaction bytes |
| --- | --- | ---: | ---: | ---: |
| Mint | 81, 189, 0, 281 | 1 | 3 | 1,430 |
| Transfer | 81, 281, 326 | 1 | 2 | 1,515 |
| Burn | 81, 189, 245 | 1 | 2 | 1,098 |

Slot 0 is SighashAllOnly. The mint's raw empty slot 2 continues Alice's group. The only mutable bytes are the 65-byte seals in slots 0 and 1. The zero-filled placeholder in the layout review fixes the signing region. The signing digest follows [the upstream procedure](SIGNED_NODE.md#what-each-signature-covers), including the decoded Co-Build message, raw transaction hash, resolved input Cells and data, and the length-prefixed extra Spore witness. The post-signing check preserves every other byte. The independent replay recomputes the digest with a second BLAKE2b implementation and recovers both keys.

Each of the 12 steps has five negative node dry runs. Changing the Spore Action's `script_info_hash` and refreshing both signatures succeeds. Restoring either old seal in isolation rejects that signer. With fresh signatures, an incorrect Co-Build action, incorrect Spore claim or raw empty Spore slot rejects the expected Type. The incorrect claim changes the mint digest, transfer recipient or burn ID. Each saved rejection checks group, deployed code hash and numeric exit in the node record and CKB-VM. All 60 rejected. The same Spore expectations apply to every arm. The incorrect claims return 12, 13 and 12. The empty slot returns 8.

## Script cycles in the first run

| Translated Type | Both original Locks | Co-Build Type | Spore Type | All Types | All groups |
| --- | ---: | ---: | ---: | ---: | ---: |
| Neither | 18,674,831 | 164,634 | 299,244 | 463,878 | 19,138,709 |
| Co-Build only | 18,705,088 | 57,253 | 299,244 | 356,497 | 19,061,585 |
| Spore only | 18,680,632 | 164,634 | 200,559 | 365,193 | 19,045,825 |
| Both | 18,687,492 | 57,253 | 200,559 | 257,812 | 18,945,304 |

Each row sums three committed application transactions. Deployment and dry-run controls are separate. The observer measures 52 groups. It requires exact agreement with the group scheduler on cycles and exit, then with the node's dry run on the sum. The original Lock dynamically links auth in one VM. The pinned CKB test harness uses ckb-testtool 1.1.1, ckb-script 1.1.0 and ckb-vm 0.24.14 with a 100 million cycle ceiling per transaction.

With both translations, Type work fell by 206,066 cycles (44.42%). The whole transactions used 193,405 fewer cycles. Different signatures and inputs make Lock costs vary even when the program stays fixed. These totals describe one deployment. The mixed pairs isolate the observed Type savings for each implementation. The group sum does not measure block propagation, fees or end-to-end latency.

| Program | ELF bytes | Peak observed stack bytes | Maximum touched guest bytes |
| --- | ---: | ---: | ---: |
| Original Co-Build Type | 40,160 | 1,808 | 585,728 |
| Translated Co-Build Type | 4,448 | 2,496 | 12,288 |
| Original Spore Type | 75,744 | 2,560 | 3,166,208 |
| Translated Spore Type | 33,008 | 5,376 | 45,056 |
| Original Lock including dynamic auth execution | 66,784 | 1,587,856 | 2,736,128 |

A [second deployment](joint-repeat.json) used new keys and outpoints. The [second replay](joint-repeat-groups.json) recovered the same Type cycles group by group, the same transaction sizes and the same slot lengths. Whole-transaction sums changed to 19,202,603 cycles with both originals and 18,998,776 with both translations. Together the deployments cover 24 committed application transactions, 24 positive controls, 120 negative controls and 104 measured groups. The two setup transactions are separate. The two samples cannot establish a typical saving.

Stack displacement increased for both translations. Touched pages include program pages. These are maxima over individual groups in this sample. The two Type ELFs total 115,904 versus 37,456 bytes. With identical deployment overhead the payload difference is 78,448 CKB. This test allocates ELF length plus 100 CKB per code Cell. All six files are deployed together for comparison. The Lock ELF excludes the separately deployed auth library.

## Reproduce

Start with the [standard build prerequisites](../README.md#reproduce). The script fetches [the independent Spore implementation](https://github.com/CellScript-Labs/cellscript-spore/tree/ad560a5eeb8663a24db280c5b1094aaebbf65aac) at [spore.rev](../spore.rev). Its build pins upstream Spore `9e577ea6` and Co-Build `bdb0c745`. The other Type follows Co-Build `e29514f9`. Both translations use [the same compiler](../compiler.rev). Each original and translated executable is rebuilt and checked against the deployed hashes before replay. Each saved receipt omits the six program bodies.

```bash
rustup toolchain install 1.74.0 --profile minimal --target riscv64imac-unknown-none-elf
./scripts/joint.sh --saved
```

For a new local chain follow the [node prerequisites](SIGNED_NODE.md#reproduce) and run `./scripts/joint.sh --live`. The script repeats the saved replay first. It writes separate transactions and group results in the printed directory. Fresh cycles are compared against their own transaction receipts. The signed study uses a host builder. The [raw witness issue](ISSUE_RAW_WITNESSES.md) describes why the current ProtocolBundle and Recipe signing path cannot represent these slots. No Developer or Architect admission is asserted.
