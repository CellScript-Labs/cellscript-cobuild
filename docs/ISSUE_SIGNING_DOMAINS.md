# Bounded personalized BLAKE2b over ordered inputs

Tracked in [CellScript #145](https://github.com/CellScript-Labs/CellScript/issues/145). High priority for translating the two Co-Build Lock demos. Observed with [compiler 1f465296](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8), Edition 2027, package 0.33.0-alpha.2 and Rust 1.97.1.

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

## Parameter aliases and chunk boundaries

[The machine-readable vectors](signing-vectors.json) fix nine domain names, exact 16-byte parameters, six payloads and 54 BLAKE2b-256 digests. A third implementation, the host standard library's BLAKE2b with a 32-byte digest and explicit personalization, generated the expected values. The [Rust comparison](../node/tests/signing_domains.rs) checks both blake2b-ref and blake2b_simd for every digest and at all 5,850 two-part split positions, including an empty update. The payloads are empty, `abc`, and ascending bytes modulo 256 for lengths 127, 128, 129 and 257.

```sh
cargo test --locked --manifest-path node/Cargo.toml --test signing_domains -- --test-threads=1
```

The original [Co-Build parameters](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/blake2b.rs), [SLH-DSA domains](https://github.com/CellScript-Labs/cellscript-quantum-resistant-lock/blob/27c69922928c558d5e9ed1654ce8cc49ac44f3ea/node/src/authorization.rs) and [ML-DSA and Falcon domains](https://github.com/CellScript-Labs/cellscript-mldsa-falcon/blob/6937d33b7330002b414b5a47dbf5d1f9a8c57a92/node/src/authorization.rs) yield nine distinct parameters. Four names are shorter than 16 bytes. Appending a zero to any of those four names yields the same zero-padded parameter and the same digest. Compare effective parameters when checking domain separation. Keep the display spelling as provenance. Reject oversized parameters before hashing.

The byte streams `a` followed by `bc` and `ab` followed by `c` produce identical digests. Prefixing each field with its little-endian u32 byte length distinguishes them in the test. The original protocol decides field encoding. Adding a new length prefix to an existing signing format can invalidate every signature. These host results test initialization and byte framing. They make no claim of on-chain transcript support.

## Transaction and signer identity

The [ten-project inventory](SIGNING_COVERAGE.md) checks 91 application transactions. Nine contain distinct signers sharing a digest. The Co-Build mint controls produce three messages for the same raw transaction. The two recorded Fiber revocations produce one message for different raw transactions and Lock hashes. Check the complete signing request before dispatch even when a digest has already been computed.

## Signed range extension

[Four independently signed OTX settlements](OTX_EXTENSION.md) retain their first signature across a transaction hash change. The reference verifier reconstructs the same message for the retained segment. All four first candidates pass dry runs. Only the extended transactions are submitted. This tests an explicitly programmed application flow with the original OTX Lock.
