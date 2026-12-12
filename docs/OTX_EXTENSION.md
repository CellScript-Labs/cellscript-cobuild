# Extending a signed OTX transaction

**All four settlements committed with the first signature unchanged.** Both deployments use the [pinned original OTX Lock](https://github.com/cryptape/ckb-transaction-cobuild-poc/tree/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-otx-lock-demo). The Type column identifies the earlier mint and rotation in each lifecycle. Neither Type executes at OTX settlement.

This is an interoperability control for existing OTX clients. It does not specify the default witness format or signing flow for a new CellScript-native application.

## A position changes while the bytes stay fixed

1. The first party signs one input, its resolved output and data, one new output and data, the message, range counts and three CellDeps. The [builder](../node/src/wire.rs) writes the start record at index 0 and the first signed segment at index 1. A local CKB node executes this 578-byte candidate in a dry run. It remains unsubmitted so its input can be used in the final transaction.
2. The [second step](../node/src/lifecycle.rs) checks that removing the proposed suffix would reproduce the first transaction. It uses only the second party's key. It adds one input and one output with data, signs a second range with zero remaining dependencies and appends a witness at index 2. The resulting 929-byte transaction has a different hash. The node verifies and commits it.
3. The [independent replay](../node/src/verify.rs) resolves the inputs, reconstructs both range digests using a second BLAKE2b implementation and recovers the required signers. It checks the first digest in both candidates. The [receipt test](../node/src/receipts.rs) executes each candidate in CKB-VM and matches its recorded node cycles.

| Candidate | Inputs | Ordered witness lengths | Absolute index 1 | First OTX segment |
| --- | ---: | --- | --- | --- |
| First approval | 1 | 40, 181 | Extra | Segment 0 |
| Final transaction | 2 | 40, 181, 181 | Aligned with input 1 | Segment 0 |

The [upstream parser](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/lib.rs) walks adjacent segments after the start marker. Its segment ordinal survives this extension. A reader selecting the first extra witness would now select another segment. Re-resolve each reader against the new candidate before retaining an approval. This example gives no permission to append to a different signing profile.

## Measurements

| Run | Earlier Type | First dry run cycles | Final transaction cycles |
| --- | --- | ---: | ---: |
| [A](otx-staged.json) | Original | 3,106,175 | 6,288,845 |
| [A](otx-staged.json) | CellScript | 3,110,234 | 6,295,394 |
| [B](otx-repeat.json) | Original | 3,096,582 | 6,255,349 |
| [B](otx-repeat.json) | CellScript | 3,114,092 | 6,272,353 |

These are complete Script costs from local node dry runs. The final transaction verifies two groups. New keys, signatures and outpoints differ between deployments. No compiler overhead is inferred from these deltas. The [node pin](../node/ckb.rev), binary digest, genesis, executable hashes, updated cells and signed bytes are in each receipt. The receipt loader restores omitted code from the pinned build.

A 32-byte prefix reader, the full signed-segment checker and a whole-payload CKB hash reader observe the same bytes. Changing the first count immediately after the prefix, or changing the final seal byte, preserves the prefix and changes the full hash. Both edits fail the signed-segment check. A 31-byte candidate fails the bounded read. Seven host controls per settlement cover these three edits, `since`, output data, capacity and dependency order. A separate cross-arm substitution fails the retained-prefix check. The two changed-output node controls in each settlement still reject at the corresponding original Lock with exit 5. The full lifecycle retains all 11 negative node cases per arm.

## Reproduce and scope

After the [normal build](../README.md#reproduce), reproduce both saved deployments with the following command.

```sh
cargo test --locked --manifest-path node/Cargo.toml receipts::signed_prefix_survives_otx_extension -- --exact --nocapture
```

Use [the local node procedure](SIGNED_NODE.md#reproduce) for a new deployment. The experiment uses the existing application builder, explicitly ordered participants and external verification. It covers no general dependency solver, automatic compatibility inference, on-chain CellScript signing transcript or SDK authorization for mutable raw bytes. The [shared principle in #144](https://github.com/CellScript-Labs/CellScript/issues/144) and [#145](https://github.com/CellScript-Labs/CellScript/issues/145) keeps those capabilities separate from transport.
