# Issue candidate · Bounded personalized BLAKE2b over ordered inputs

Unfiled language and SDK request. High priority for translating the two Co-Build Lock demos. Observed with [compiler 1f465296](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8), Edition 2027, package 0.33.0-alpha.2 and Rust 1.97.1.

## Reproduction

```bash
./scripts/check.sh
cargo test --locked --manifest-path node/Cargo.toml verify::personalization_is_part_of_the_hash_state -- --exact --nocapture
```

For the same three input bytes `abc` the two [BLAKE2b implementations](../node/src/verify.rs) reproduce the following 32-byte digests using the [original domains](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/blake2b.rs).

| Personalization | Digest |
| --- | --- |
| ckb-tcob-sighash | `ab981f884d40f582e525d7ff161a581dadcfc766634c4ae410a63be993c99849` |
| ckb-tcob-sgohash | `901055cb4214120737aad97e5bbb832ac9b7a2cd2841ea876881db277d71230b` |
| ckb-tcob-otxhash | `966675753f4795dc6d01a2ac5cb9019e06806f4ea812adf16f38d7ca4588b00c` |

All three differ from the ordinary CKB hash of the payload and the ordinary CKB hash of the domain followed by the payload. The [signed study](SIGNED_NODE.md) uses all three with real resolved inputs and signatures.

## Expected and observed behavior

An author needs to bind the personalization parameter and ordered, bounded byte reads to the same digest in the executable and off-chain builder. The [documented signing operation](https://github.com/CellScript-Labs/CellScript/blob/1f465296582894c0269e890a6fd05c8f9fc1e1b8/docs/CELLSCRIPT_0_30_CKB_RUNTIME_VIEW_MATRIX.md#L114-L115) zeroes a WitnessArgs lock and uses u64 witness lengths. The [hash operations](https://github.com/CellScript-Labs/CellScript/blob/1f465296582894c0269e890a6fd05c8f9fc1e1b8/src/types/calls.rs#L408-L425) for gathering bounded bytes provide prefix and suffix arguments. These APIs do not expose the required 16-byte initialization parameter. Using them unchanged would alter the signed bytes. The current implementation retains the original Lock executables.

## Proposed acceptance

Evaluate a general bounded streaming BLAKE2b operation with an explicit fixed-size personalization and a typed list of context reads. Preserve the ordinary CKB and zero-lock operations. Bind the domain, read order, lengths and limits in ProofPlan, EffectFacts and builder output. Check the vectors above and the signed receipts against an independent implementation. Include invalid lengths, reordered ranges and domain substitutions. Keep message layout, signer policy and order semantics in protocol source.
