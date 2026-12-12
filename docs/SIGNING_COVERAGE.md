# What a transaction hash and a signing digest identify

A wallet needs to keep the proposed transaction, the message and each authorization separate. In this sample **nine transactions have two different Lock groups signing the same digest**. A single message can therefore require multiple signing requests. Reusing a digest must preserve both authorization checks.

This [#145](https://github.com/CellScript-Labs/CellScript/issues/145) study uses [pinned receipts](signing-corpus.json) from ten independent projects. It records [126 input Lock groups](signing-coverage.json) in 91 application transactions on the pinned [CKB integration chain](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea). The [host test](../node/tests/signing_coverage.rs) groups inputs by the entire resolved Lock Script. It reconstructs 108 group digests and obtains 98 distinct values. The other 18 groups enforce order, proof or channel rules outside these transaction message profiles. A null message in the report leaves that responsibility with the protocol.

## Three distinctions for the SDK

1. **Same transaction body, different messages.** Each Co-Build mint retains its raw transaction bytes across the committed variant and two successful dry runs. Changing either the decoded message or the extra witness produces three distinct digests per arm. The test recovers both expected keys for all six variants. None of the eight original seals checked against the two changed messages per arm recovers its intended signer.
2. **Same message, different signers.** Six Co-Build transactions, the Fiber opening and two iCKB order postings each require two distinct Lock arguments for a shared digest. The test checks both signatures. Using the digest alone to deduplicate signing requests would discard a required signer.
3. **Same message, different transactions and scripts.** The two committed Fiber revocations have different raw transaction hashes and different Lock hashes. Both verify Schnorr signatures over `baaee84b04be0abcdcaf11c8834ec3a44198646a76d09ec2adfe024343ac41db`. The selected revocation signs the first packed output, its packed data, the first 28 argument bytes and the big-endian version. Separately, reversing the funding transaction's CellDeps changes its raw hash and preserves its channel message in both arms. The original profile deliberately clears CellDeps before hashing that body.

These are expected consequences of the selected signing rules. They establish no implementation fault in an existing cache. They demonstrate why reproducing the preimage and deciding whether an authorization applies are separate checks.

## Inventory

The links identify the protocol-specific node experiments. The table counts input Lock groups. Type checks, participant signatures inside a channel state and the number of keys under a threshold policy have different denominators.

| Study | Transactions | Groups | Reconstructed messages | Selected signing and delegation boundary |
| --- | ---: | ---: | ---: | --- |
| [Bitcoin SPV](https://github.com/CellScript-Labs/cellscript-bitcoin-spv/blob/c18590a4e2543ed47368859645b6b231e41025f2/docs/SIGNED_NODE.md) | 14 | 14 | 14 | A single owner covers the input group and the proof or update carried in `output_type`. The proof verifier is separate. |
| [Co-Build](https://github.com/CellScript-Labs/cellscript-cobuild/blob/b30fb96984aee1296a5f1688ddda850c8da11692/docs/SIGNED_NODE.md) | 10 | 18 | 18 | Fourteen groups use the original ordinary demo Lock with or without a message. Four use original OTX Locks with separate input, output and dependency ranges. Only the Type is translated. |
| [Fiber](https://github.com/CellScript-Labs/cellscript-fiber/blob/53b6c933dfac3f5519de0f7f9ed8daf5d9b83243/docs/SIGNED_NODE.md) | 11 | 12 | 12 | Two ordinary opening groups, four aggregate funding signatures, four individual settlement signatures and two aggregate revocations. The channel path retains the auth verifier. |
| [iCKB](https://github.com/CellScript-Labs/cellscript-ickb/blob/16551435ec9bebed369f90e1a0414162e5f5db3c/docs/SIGNED_NODE.md) | 6 | 10 | 6 | Both parties sign each posting. The buyer signs each payout. Four order groups enforce settlement. These are test assets. |
| [ML-DSA and Falcon](https://github.com/CellScript-Labs/cellscript-mldsa-falcon/blob/6937d33b7330002b414b5a47dbf5d1f9a8c57a92/docs/SIGNED_NODE.md) | 12 | 18 | 18 | RustCrypto, fips204 and Falcon trials bind group-local fields and extras. Original verifiers check signatures under the selected policies. |
| [Nervina DEX](https://github.com/CellScript-Labs/cellscript-nervina-dex/blob/a2894112b50f4030290d9dfa7a59e606e4ea9274/docs/SIGNED_NODE.md) | 6 | 10 | 6 | Ordinary signatures cover posting, buyer or owner inputs. Four order groups validate the fills and cancellations. |
| [Perun](https://github.com/CellScript-Labs/cellscript-perun/blob/f274f94b5e9b2af68433cf9b9c68e7e9bb1a5af1/docs/SIGNED_NODE.md) | 6 | 12 | 6 | One ordinary signature per transaction. Six channel or funds groups remain separate. The original channel logic verifies the participants' [ABI-encoded state commitment](https://github.com/CellScript-Labs/cellscript-perun/blob/f274f94b5e9b2af68433cf9b9c68e7e9bb1a5af1/node/src/abi.rs) at close. |
| [SLH-DSA](https://github.com/CellScript-Labs/cellscript-quantum-resistant-lock/blob/27c69922928c558d5e9ed1654ce8cc49ac44f3ea/docs/SIGNED_NODE.md) | 4 | 6 | 6 | Single-key and mixed policies use MessageAll. The policy commitment has its own domain. The original verifier checks signatures. |
| [RGB++](https://github.com/CellScript-Labs/cellscript-rgbpp/blob/5143b9240b4bac511802e98a8d294f04b400c886/docs/SIGNED_NODE.md) | 16 | 20 | 16 | The sponsor signs deployment, funding and release. The recipient signs the spend. Four time Lock groups require proof verification outside the sponsor's signature. |
| [Spore](https://github.com/CellScript-Labs/cellscript-spore/blob/e779f6d3b578af584c66867dbcdb6850e510899c/docs/SIGNED_NODE.md) | 6 | 6 | 6 | Each ordinary signature includes the additional seal-first Spore action. The Type validates the action. |

## Covered bytes

- The 56 standard groups hash the transaction hash, a first WitnessArgs with a zeroed 65-byte lock, remaining group witnesses and extras. Witness lengths use little-endian u64. The test preserves all other fields.
- Co-Build uses [personalized BLAKE2b](ISSUE_SIGNING_DOMAINS.md). Ordinary groups cover the optional decoded message, transaction hash, each resolved CellOutput and framed data, then the extra witness. The OTX samples each bind one range. The first range takes the dependencies. The second takes none. The field lengths and counts use little-endian u32. The [joint study](JOINT.md) separately exercises two layouts with the same union tag.
- All 24 MessageAll digests match their receipts. The order is transaction hash, resolved outputs and framed input data, serialized first input and output type options, later same-group witnesses and extra witnesses. Removing the first lock field preserves all 24 digests. Replacing the present empty `output_type` with an absent field changes all 24. In 56 further single-slot edits, the message changes for 32 covered reads and remains identical for 24 edits outside the selected group and extras. These are digest comparisons only. An unchanged digest never grants permission to edit a witness.
- The group tests recover 78 ECDSA public keys and verify six aggregate Schnorr signatures. For the 24 PQ messages this study checks digest parity. The owning projects perform algorithm-specific verification. The group receipts do not certify every branch of any protocol.

The raw transaction hash is recomputed in 87 cases. Four RGB++ deployments omit code payloads and use the pinned receipt hash. Four separate releases omit the proof bytes from another group's witness. That group is outside the sponsor's digest. The [RGB++ replay](https://github.com/CellScript-Labs/cellscript-rgbpp/blob/5143b9240b4bac511802e98a8d294f04b400c886/node/src/receipts.rs) restores those bytes and checks them separately. The cross-project test trusts the pinned parent records for outpoint resolution. It never fills missing fields with empty data.

## Reproduce

Use the [project prerequisites](../README.md#reproduce). The default test checks the three mint variants without network access after setup. The second test reads 12 public receipt files, verifies SHA-256 before parsing and compares the resulting transactions and groups with the entire pinned report. CI runs both tests.

```sh
./scripts/prepare.sh
cargo test --locked --manifest-path node/Cargo.toml --test signing_coverage -- --test-threads=1
cargo test --locked --manifest-path node/Cargo.toml --test signing_coverage -- --ignored --exact compare_ten_projects --test-threads=1
```

For offline use after dependency preparation, set `GTP_CHECKOUTS` to the absolute parent directory of independent `cellscript-*` clones containing the listed commits. The test reads only Git objects at those pins. No working files, signing keys, node or blockchain connection are needed for the receipt comparison.

The signed experiments used CellScript `1f465296582894c0269e890a6fd05c8f9fc1e1b8`. The test uses Rust 1.97.1 and the [locked dependencies](../node/Cargo.lock). This is a host replay of existing data. It does not implement a language transcript, prove Recipe admission or run a fresh joint deployment. [#144](https://github.com/CellScript-Labs/CellScript/issues/144) separately governs which participant may change each byte.
