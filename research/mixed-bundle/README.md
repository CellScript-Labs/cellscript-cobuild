# Checked native entry with frozen external witnesses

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

The public [compiler pin](../../compiler.rev) builds the ordinary VM and signed-node study. This optional experiment requires the separate [development revision](compiler.rev) with frozen raw slots and a checkout containing the [SDK pin](sdk.rev). The development commit may be unavailable in a public clone. The research path is outside the public CI claim.

```bash
./scripts/check.sh
research/mixed-bundle/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The script exports the two commits into disposable directories below `target` using Git archives. It builds locked dependencies and compares the complete report and both generated SDK encodings. No network submission occurs. The two actual deployments in the [singleton experiment](../../docs/ENTRY_MODES.md) are separate from the mixed receipt used here.
