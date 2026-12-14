# Native and custom entries with frozen external witnesses

**An admitted CellScript program can read an entirely external witness format.** The original Co-Build Lock shares a raw slot with a custom Type in the signed experiment below. Both Developer and Architect accept that combination. Each bundle has one actual CellScript Type. Transactions consisting solely of external programs still need another construction and verification path.

## No WitnessArgs required

A fresh [pinned node deployment](readers.json) ran the two original-encoding and native controls plus the [explicit extra](../../src/extra.cell) and [custom reader](../../src/message.cell). The [ledger](readers-groups.json) checks all eight commits and 21 refusal controls with the full VM harness, including signatures, deployment code, funding edges and Type and Lock group costs. The following four signed transactions also passed both admission modes.

| Entry | Slot 0 | Slot 1 | Signed mint / burn bytes | Type cycles mint / burn |
| --- | --- | --- | ---: | ---: |
| [Custom](custom.json) | Message-first SighashAll, 189 B | External extra, 18 B | 658 / 597 | 10,382 / 10,398 |
| [Explicit extra](extra.json) | SighashAllOnly, 81 B | Raw native request, 44 B | 576 / 515 | 8,820 / 8,832 |

Both Type actions have zero entry parameters. The [SDK checks](check.mjs) require zero generated entry bytes, two raw slot claims, original ordering and exact witness contents. Each materializer reconstructs every signed transaction byte. Each admission mode also rejects eight one-byte edits under unchanged commitments, one for each physical slot in each transaction.

The custom Type and upstream Lock both interpret the first witness. The Type checks the addressed action while the Lock enforces its own signing rules. The second witness stays in the authorization transcript. The explicit extra Type instead reads the first extra directly. Its 44 bytes follow the typed request layout by application choice. This is a separately compiled reader. No deployed wrapper acquires a relocation option.

The custom and extra entries each have 16 ProofPlan records and zero strict issues at the development pin. The inferred context reads include witness access. Those facts cannot determine the signed digest or parse an arbitrary external schema. Materialization uses a single application packing role to freeze the bytes. The [independent VM replay](../../node/src/placement/replay.rs) and wallet recovery check the real programs.

The custom ELF changed from 4,920 to 4,928 bytes between the public and development compilers. The deployment check correctly refused the public transaction for that build. We created the separate deployment above with the new program. The extra and native ELF hashes stayed unchanged. See the [feedback register](../../CELLSCRIPT_FEEDBACK.md) for the measured cost change.

## A native entry next to external slots

The [saved mixed spend](../../docs/MIXED_INPUT.md) includes one CellScript Type, one upstream Co-Build Lock and, on the burn, a standard CKB Lock. The [measured Recipe projections](evidence.json) bind the actual entry and its deployment. Only the Type has a CellScript artifact. The other programs retain their existing wire formats and require the independent signature checks and full transaction executions in [the node replay](../../node/src/placement/mixed/replay.rs).

| Operation | Type head | Declared table | Compiled-source materialization | Independent materialization |
| --- | ---: | ---: | --- | --- |
| Mint | Output 1 | 1 | All 886 bytes match | All 886 bytes match |
| Burn | Input 0 | 0 | All 851 bytes match | All 851 bytes match |
| Burn, both owners sign again with reversed inputs | Input 0 | 1 | Witness 0 conflict | Witness 0 conflict |

Each mode recompiles the actual source and checks the resulting ELF against the deployed code hash and SHA-256. Each generates its own TypeScript builder. [The SDK check](check.mjs) compares the resulting payload with the archived transaction. The two modes keep distinct assurance identities. A compiled-source report cannot be supplied to the independent materializer or paired with the independent bundle digest.

The [harness](src/main.rs) resolves the first actual Type input and falls back to the first Type output only on group absence. It declares the table location separately from that requirement. Recipe binds the named Cell ports and entry. ProtocolBundle rejects the contradictory claims at index 0 in both modes. The application supplies the group-to-witness rule here. This exercise does not demonstrate automatic discovery of every conflict.

The application assembles already signed raw records in its own transaction. The single construction writer freezes exactly the external bytes. It receives no authority to sign or change those bytes. Each raw ABI is the CKB hash of the ordered layout description in the harness. The shared-extra label identifies the construction profile. The old and standard Lock digests remain different. The main replay checks the third witness against the native action. This equality is an application condition. Preserve it explicitly where required by the business protocol.

## Reproduce

Use a full clone. The study script restores the signed revision, its compiler and its metadata in a separate directory.

The public [compiler pin](../../compiler.rev) builds the ordinary VM and signed-node study. This optional experiment requires the separate [development revision](compiler.rev) with frozen raw slots and a checkout containing the [SDK pin](sdk.rev). The development commit may be unavailable in a public clone. The research path is outside the public CI claim.

```bash
./scripts/check.sh
research/mixed-bundle/study.sh --bundle /path/to/CellScript /path/to/ckb-sdk-rust
```

The script extracts both pins into disposable directories and keeps the public VM harness and development compiler in separate Cargo targets. It compares all six accepted transactions, the placement conflict, the changed-byte controls and the saved VM results offline. The [public singleton deployments](../../docs/ENTRY_MODES.md) remain separate.

For a fresh local trial after the replay, set `CKB_BIN` as in [the node instructions](../../docs/SIGNED_NODE.md) and run the commands below. The node uses the original Lock and Rust Type control along with the three reviewed CellScript ELFs. The fresh chain uses its own keys and funding. The frozen bundle evidence continues to bind its own deployment.

```bash
./scripts/prepare.sh --node
export RUN_DIR=$(mktemp -d "$PWD/target/readers.XXXXXXXX")
cargo run --locked --manifest-path node/Cargo.toml -- --readers
READER_RUN="$RUN_DIR" cargo test --locked --manifest-path node/Cargo.toml placement::replay::readers -- --ignored --exact
cp target/mixed-review/readers-groups.json "$RUN_DIR/"
```
