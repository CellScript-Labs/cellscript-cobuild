# A compact entry and an 8,193-byte signed witness

One owner minted a receipt and later burned it as the sole input with each of two Locks. The transaction carried the same deterministic material in a separate raw witness. The [Type](../../../src/stream.cell) checked its BLAKE2b digest against 32 bytes of Cell data at both steps. This is an application experiment extending the demo. The original Co-Build Lock, its auth dependency and the genesis secp256k1 Lock are unchanged.

## Physical slots and signing

| Deployment | Witness 0 | Witness 1 | Witness 2 | Signed mint / burn bytes |
| --- | --- | --- | --- | ---: |
| Standard wallet | 133-byte WitnessArgs with a 65-byte seal and 44-byte CSARG | 8,193-byte material | absent | 8,760 / 8,679 |
| Original Co-Build Lock | 81-byte SighashAllOnly | 44-byte CSARG | 8,193-byte material | 8,797 / 8,716 |

Both CSARG payloads encode the target Script hash followed by the u32 operation. The target differs by deployment. The standard wrapper selects the first group output on mint and first group input on burn. The explicit `via_extra` reader has zero native parameters. It requires exactly two extras starting at the absolute input count and checks the entry magic, size, recipient and operation. The deployed reader determines placement. There is no scan for an alternative entry.

The [standard signer](../../../node/src/placement.rs) hashes the raw transaction hash followed by the zeroed-seal table and material, each framed with its u64 little-endian length. The [Co-Build signer](../../../node/src/wire.rs) uses `ckb-tcob-sgohash` and the raw transaction hash, resolved input CellOutput, framed input data, framed CSARG and framed material, in order. That path uses u32 lengths. The [pinned implementation](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/lib.rs) scans the whole witness vector for a recognized message. These data bytes do not encode one. Other content needs a separate compatibility check.

The [replay](../../../node/src/placement/stream/replay.rs) independently reconstructs the bodies, rehashes packed bytes with a second BLAKE2b implementation, recovers the owner and executes each entire transaction. The [group records](stream-groups.json) include the exact signing digest, domain, ordered reads and framing. Both [Developer and Architect](check.mjs) materialize the [native](native.json) and [extra](extra.json) transactions byte for byte. They also reject a changed final byte under the original commitment for each raw slot. The signing code runs outside the generated builders.

## Controls on every step

| Change | Standard path | Co-Build path |
| --- | --- | --- |
| Change byte 8,192 after signing | Lock −31 | Lock 5 |
| Sign the changed bytes, keep the Cell commitment | Type 5 | Type 5 |
| Sign 8,194 bytes | Type 68 | Type 68 |
| Sign with material and entry switched | Type 25 | Type 5 |

Each deployment pair produced four committed business transactions and 16 rejected dry runs. The signed reversal places the large material inside WitnessArgs on the standard path. The other reader sees an invalid CSARG size. The [earlier receipts](../../../docs/stream.json) and [new receipts](stream.json) retain the negative seals and node results. The replay regenerates the remaining fields and checks each refusal against the exact program, source and exit.

## Measured Type groups

Both runs used the [same local CKB revision](../../../node/ckb.rev), fresh funding, fresh keys and separately deployed binaries. The [first compiler](../../../compiler.rev) and [0.40 development pin](compiler.rev) compile the same source. The first uses direct entry selection and the second a frozen package. These are observed differences across builds. Whole-transaction cycles include signature verification. [Earlier group costs](../../../docs/stream-groups.json) and [current group costs](stream-groups.json) report both groups and reconcile their sum to the node.

| Compiler | Entry | ELF bytes | Code Cell CKB | Mint cycles | Burn cycles | Stack bytes | Touched guest bytes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `1f465296` | Standard | 11,776 | 11,876 | 187,314 | 186,298 | 8,800 | 28,672 |
| `6e4438686` | Standard | 11,744 | 11,844 | 187,279 | 186,260 | 6,560 | 24,576 |
| `1f465296` | Extra | 12,704 | 12,804 | 187,969 | 187,985 | 4,832 | 24,576 |
| `6e4438686` | Extra | 12,672 | 12,772 | 187,934 | 187,947 | 2,576 | 20,480 |

Deployment includes 100 CKB of allowance per program. Stack is the observed span from entry SP to minimum SP. Guest-page coverage is cumulative. Each new ELF saves 32 bytes. The standard path uses 2,240 fewer stack bytes and the explicit reader uses 2,256 fewer. Both paths use 35 fewer cycles on mint and 38 fewer on burn.

[Proof and effect comparison](proofs.json) checks seven inferred context reads per entry across both revisions. All records report checked runtime coverage and strict checks find no issues. The old and new profiles emit different counts and selectors. A computed selector shown as `$tmp` cannot by itself tell a wallet which slot to sign.

## Reproduce

Use a full clone. The study script restores the signed revision, its compiler and its metadata in a separate directory.

From the repository root with the [normal prerequisites](../../../README.md#reproduce), Node.js 22.18 or later and the pinned Rust toolchains, run

```bash
./scripts/check.sh
research/mixed-bundle/study.sh --stream
```

The first command verifies the original binaries and replays the baseline. The second extracts the pinned compiler and SDK commits, rebuilds both artifacts, checks the Recipe, materializes the signed bytes, reruns both script groups and compares the records. To produce independent evidence on disposable local chains, supply a local executable at the pinned node revision or allow the node script to build it.

```bash
./scripts/node.sh --stream
./scripts/node.sh --stream-reviewed
```

Keep the material available to the holder. A digest alone cannot reconstruct it. The Type enforces receipt shape and content binding. The harness checks capacity, owner and parent identity for these particular transactions. No cryptographic proof system or general wallet coordination is claimed. An existing Type cannot switch its entry rules by changing a wallet setting.
