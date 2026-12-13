# CPC signing on the common compiler revision

The [first deployment](e.json) and [second deployment](f.json) use
[the same compiler](compiler.rev) as the other nineteen private-node
studies. Both runs used CKB 0.207.0 at `f7fa44367`. The executable
is 24,072 bytes and has CKB data hash
`0x065e1deca649416c1f9fae446c23fd2dab5b67ad55bc5f9c5e01dc2f8606bc91`.
Each deployment has its own policy and six new participant identities.

| Signed step | First transaction cycles | Second transaction cycles |
| --- | ---: | ---: |
| Initialize | 3,186,234 | 3,166,469 |
| Migrate | 4,574,330 | 4,537,432 |
| Hybrid | 4,582,998 | 4,571,910 |
| Rotate | 7,403,934 | 7,414,331 |
| Exercise | 4,606,444 | 4,568,675 |

The private node accepted all ten steps and rejected sixteen controls
per deployment. The driver checks the Developer and Architect SDK
encodings, the compact and full witness placeholders, partial rotation
extension, verifier identities and group costs. Its offline replay
reproduced both receipt files byte for byte. Each pair of SDK projections
describes the same signed transaction.

## Reproduction

Use a full clone containing the [driver revision](driver.rev) and
the toolchains from the [CPC study](../../signing-stages/cpc).
Run from the repository root with Node 22.18 or later.

```sh
research/authoring-v16/signed/replay.sh
```

The driver extracts the measured compiler, CKB SDK and Fiber verifier
at their original Git object IDs. It uses the [migrated source](../source)
and checks [both receipt hashes](receipts.sha256) before replay.
The two files have the same driver slot names as the earlier trial
and reside in a separate directory.

For fresh local keys and a new integration chain, run
`./scripts/prepare.sh --node` and build CKB at [the node pin](../../../node/ckb.rev).
Set `CKB_BIN` to the absolute path of that binary. Append `--fresh`
to the replay command. The two new reports appear under
`target/authoring-v16-signing/<compiler-revision>/fresh-{e,f}.json`
unless `CPC_CACHE` selects another build directory.

These observations apply to the listed signing paths and local node
only. They grant no deployment approval or equivalence claim.
