# CPC with explicit signing messages

[CellScript db1f3b86c](compiler.rev) binds the length of each selected
witness to its own read. The wallet selects the complete extra witness
with a little-endian 64-bit length. The prefix stops after the normalized
group head. Policy members keep the unframed raw transaction with the
policy identity as a prefix and `cs-cpc-auth-v1` as personalization.

The [driver patch](driver.patch) reconstructs every signing plan from
the transaction, authority and verifier contracts. Only the signed
transactions and public receipts cross the experiment boundary. It
never loads a previous signing session. Compact and full placeholders
produce the same final wallet descriptor and message in Developer and
Architect mode. Both generated SDKs independently recompute the framed
wallet input from the signed transaction. Dropping the frame changes
both the commitment and digest. The wallet signature, policy approvals,
partial rotation extension and original rejection checks remain in force.

## Results

The [first](e.json) and [second](f.json) deployments on the pinned CKB
integration node used fresh test identities. Each accepted five steps and
rejected sixteen controls at the same group positions and exits as the
[prior pair](../paired-spans/cpc/README.md). All four deployments use the
same 24,072-byte CPC executable with CKB data hash
`0x06c7a6172a05dd362a9d1a1a0372982e8a53fe13d42a0445e996526f6f346098`.
The parent stack peaked at 17,520 bytes. Each receipt also records
external verifier execution and scheduler costs.

| Step | First transaction cycles | Second transaction cycles |
| --- | ---: | ---: |
| Initialize | 3,189,143 | 3,179,409 |
| Migrate | 4,580,528 | 4,544,057 |
| Hybrid | 4,584,832 | 4,572,799 |
| Rotate | 7,389,046 | 7,374,987 |
| Exercise | 4,579,175 | 4,539,248 |

## Reproduction

Use a full clone, GNU patch, Node 22.18 or later and the
[CPC prerequisites](../signing-stages/cpc). Run from the repository root.

```sh
research/session-v3/replay.sh --reference
research/session-v3/replay.sh
```

The first command replays the two prior receipts. The second checks all
four against their SHA-256 records and replays all 20 transactions and
64 rejections, comparing the resulting receipt files byte for byte.
The driver and both reference files come from [one archive](driver.rev).
The script uses the measured SDK, compiler and Fiber verifier pins.

For another local trial run `./scripts/prepare.sh --node`, build CKB
at [the integration revision](../../node/ckb.rev), set `CKB_BIN` to the
absolute binary path and run `research/session-v3/replay.sh --fresh`.
The two reports appear in `target/session-v3/<compiler-revision>` unless
`CPC_CACHE` selects another directory. This CPC profile uses one extra
witness and prehashed ECDSA and Schnorr. Interleaved framing and direct
Schnorr messages have separate host tests in the adapter.
