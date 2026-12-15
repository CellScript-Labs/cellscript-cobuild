# Signed Co-Build transactions on an isolated CKB node

This study holds both Rust Locks fixed. The [full comparison](LOCKS.md) also replaces the ordinary and OTX Locks.

## Reproduce

On Linux x86-64 install the [regular prerequisites](../README.md#reproduce) and the [CKB build dependencies](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea). Use an empty working tree apart from the checked-out sources.

```bash
rustup toolchain install 1.95.0 --profile minimal
./scripts/node.sh
```

The [runner](../scripts/node.sh) runs the offline checks and creates a disposable chain on local listeners. It builds CKB 0.207.0 at [f7fa4436](../node/ckb.rev) unless `CKB_BIN` names a trusted binary built at that revision. The runner checks the version string and records the executable SHA-256. The [saved trial](signed.json) used `4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb`. The [integration spec](https://github.com/nervosnetwork/ckb/blob/f7fa4436737756f97a24e254f22c13a36316ecea/test/template/specs/integration.toml) supplies dummy mining and zero cellbase maturity. Fees are zero. Keys are generated in memory. There is no wallet or public network.

Each invocation writes `signed.json` to the printed directory and runs a separate offline replay of that file. New keys, OutPoints, transaction hashes, signatures and cycle counts vary. Two fresh local runs reproduced the verdicts. The node receives ordinary `send_transaction` submissions for successful transactions and `dry_run_transaction` for controls. The harness checks inclusion, witness bytes, new live Cells and consumption of inputs.

## Programs and transactions

The [pinned PoC](https://github.com/cryptape/ckb-transaction-cobuild-poc/tree/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) supplies the Rust demos, the auth executable and secp256k1 table. [Build flags](../scripts/reference.sh) and [SHA-256 checks](../scripts/references.sha256) cover all three reference programs and the two external dependencies. The genesis secp256k1 table must match the PoC bytes exactly. Both Rust Locks use the upstream dynamic auth library. Only the [Type program](../src/message.cell) is translated in this experiment.

The shared deployment commits auth, the ordinary Lock, OTX Lock, Rust Type and CellScript Type in outputs 0 through 4. Each code Cell reserves the file length plus 100 CKB. The Type reserves are 40,260 and 4,548 CKB. Lock and Type Scripts use `data2`. The deployment data hash changes with the implementation. Two disjoint sets of three 1,000 CKB funding Cells use the same owners, order and data. Both sets follow the [same five steps](../node/src/lifecycle.rs).

| Operation | Script activity | Rust path cycles | CellScript path cycles |
| --- | --- | ---: | ---: |
| Mint | Alice at 0 and 2, Bob at 1 carrying the single message, Type 01 created | 6,262,798 | 6,239,439 |
| Burn and mint | Alice carries two actions, BURN for Type 01 and MINT for Type 02, encoded in reverse order | 6,265,358 | 6,236,653 |
| Burn | Bob spends the Type 02 Cell | 3,106,879 | 3,068,623 |
| Payment | Two original SighashAllOnly groups fund OTX Locks | 6,192,667 | 6,161,446 |
| Settlement | Two original OTX groups sign separate ranges | 6,303,578 | 6,311,763 |

Each number is the full dry-run cost of one committed transaction, including authentication. The last two rows run no Type. Their differing costs illustrate the effects of different signatures and transaction identities. See [the isolated VM study](MESSAGES.md) for controlled Type comparisons. The CellScript two-Type transaction hash was `0xf4c5afeb58605797be821c6846c8a153ea2ee13e5cd1c817c2ea3105d4adab65`.

## What each signature covers

The [wire implementation](../node/src/wire.rs) follows the [pinned message library](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/lib.rs). The ordinary path uses a message-first SighashAll at one group's first input and SighashAllOnly for other groups. Further inputs in a group have empty witnesses. When no group carries a message the digest domain changes. Each group signs the optional Message, transaction hash, each resolved CellOutput and its length-prefixed data, then every extra witness with its length. Those lengths are little-endian u32. The [three distinct personalizations](ISSUE_SIGNING_DOMAINS.md) matter.

OtxStart is a table with four zero start indices. Two Otx records follow. Each signs one CellInput, its resolved output and data, one new output and data, and the matching counts and dependencies. The first signs all three CellDeps. The second signs zero remaining CellDeps. Neither uses HeaderDeps. Each SealPair binds the signing Lock's full Script hash.

## Controls and independent replay

Each path has 11 negative dry runs. Each must return 5 from the named group and executing code hash.

| Control | Number | Expected group |
| --- | ---: | --- |
| Change one seal at a time | 2 | Corresponding input Lock |
| Change script_info_hash or an extra witness, then restore only Alice's old seal | 2 | First input Lock |
| Sign an empty mint, wrong old action, wrong new action or wrong burn | 4 | Corresponding output or input Type |
| Change the extra witness in the message-free payment with Alice's old seal | 1 | First input Lock |
| Change each signed OTX output independently | 2 | Corresponding OTX Lock |

Re-signing the altered message and extra witness with both keys passes two additional dry runs per path. The [independent verifier](../node/src/verify.rs) uses blake2b_simd to repeat the digests computed with blake2b-ref and recovers both owners. The [replay](../node/src/receipts.rs) restores the five omitted program bodies, checks the deployment hash, reconstructs the output graph and re-executes all ten spends, four valid dry runs and 22 negative transactions with ckb-testtool 1.1.1 and a 100 million cycle ceiling. It requires exact cycles on all 14 successful executions. It also rejects changes to witness order, segment order, expected exits or recorded cycles.

CI runs this offline replay. It checks recorded commitment statuses without independently proving chain inclusion or rerunning deployment funding. The [upstream suite](../scripts/upstream.sh) separately runs five tests twice using ckb-testtool 0.10.0. Only `test_type_script` directly exercises the replaced Type. Four Lock tests serve as controls.

Both Lock implementations remain external. The original [demo fallback](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/docs/migration.md) is illustrative. A valid signature in this fixture does not establish authorization for arbitrary witness layouts. No production or public-chain readiness, Recipe admission or independent certification of the auth library is claimed.
