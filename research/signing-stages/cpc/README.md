# Cryptographic Policy Cell signing

This native [CellScript #145](https://github.com/CellScript-Labs/CellScript/issues/145) experiment follows one policy through five transactions. The policy retains its identity while the set of authorized keys changes. It uses two classical algorithms on secp256k1. The experiment makes no post-quantum, production custody or historical Co-Build compatibility claim.

## Reproduce

Use Rust 1.97.1 and Node 22.18 or newer from the repository root. The first command checks public records without starting a node. The second creates two disposable chains with fresh keys and requires the integration binary at the [pinned CKB revision](../../../node/ckb.rev). It writes new records to `target/cpc/fresh-{a,b}.json`. The program does not save private keys.

```sh
./research/signing-stages/replay.sh --cpc
CKB_BIN=/absolute/path/to/ckb ./research/signing-stages/replay.sh --cpc --fresh
```

The script checks out the [compiler and adapter](compiler.rev), [Rust SDK](../sdk.rev) and [Fiber verifier](../fiber.rev) by commit. It compiles the [Type](src/main.cell) twice and requires identical ELF bytes, zero strict ProofPlan issues and both spawn and wait effects. [Recipe admission and ProtocolBundle materialization](../src/bundle.rs) use compiled source for Developer and the independently checked bundle for Architect. The [session](../src/cpc.rs) requires identical signed bytes across both modes. [Generated TypeScript](check.mjs) reproduces the entry, descriptor, direct coverage and digest for every step.

## Authorization and state

One ordinary wallet provides a single input. Both Lock and capacity stay unchanged in the sole output. Creation consumes index 2 of the funding transaction, with empty data and no Type. Its transaction hash becomes the 32-byte Type args. The data2 Type Script hash, including that origin and the policy executable, is the stable authorization identity. A second creation with those args would require spending the same OutPoint. Every replacement consumes that Type and creates one successor. There is no burn, custody change or administrative override in this profile.

The 88-byte Cell data contains three little-endian u64 fields followed by two 32-byte key identifiers. Version is 1. Revision begins at zero and increases by exactly one, without wrap. Algorithm states 1, 2 and 3 mean ECDSA, BIP340 and both. The deployment permits only forward movement or retention. Each active identifier holds the first 20 bytes of the CKB hash of the compressed ECDSA key or x-only BIP340 key, followed by 12 zeros. Inactive identifiers are all zero. Distinct identifiers do not establish independent human custody. The harness generates a separate ephemeral key for each role.

| Step | Current approvals in order | New proofs of possession | Extra lock bytes |
| --- | --- | --- | ---: |
| Initialize | None | ECDSA A | 65 |
| Migrate | ECDSA A | Schnorr B | 161 |
| Enable hybrid | Schnorr B | ECDSA C | 161 |
| Rotate both | ECDSA C, Schnorr B | ECDSA D, Schnorr E | 322 |
| Exercise rotated policy | ECDSA D, Schnorr E | None | 161 |

The final step confirms the new pair can advance the state independently of the retired pair. Keys are authorized by the consumed policy. A newly named key proves possession before activation. The adapter pins algorithm 0 to 7 as the only allowed single-algorithm migration. A hybrid cannot drop either requirement. This is a protocol choice, with no general ordering of cryptographic strength.

## Signed bytes and trust

The policy message is BLAKE2b-256 personalized with `cs-cpc-auth-v1` over the full Type Script hash followed by the packed RawTransaction. The raw bytes commit to the predecessor OutPoint, successor data and dependency references. The consuming Type resolves the previous state. The Rust reference uses blake2b-ref. The guest streams the raw field starting at offset 12. Both algorithms explicitly accept this same 32-byte prehash. Network and interface bindings in the host session provide additional checks during coordination. The prehash has no independent genesis field.

Witness 0 holds an ordinary recoverable wallet seal and the addressed CSARG request in input_type. Operation 1 selects creation. Operation 2 selects replacement. The guest checks the operation against the actual Type group and the recipient against the executing Script hash. Witness 1 is a canonical WitnessArgs with only a lock field. Its disjoint approvals can be collected in parallel. The wallet signs last and covers this entire extra, its length and the zero-normalized first witness. A changed extra requires a new wallet signature.

The Type calls the [pinned external verifier](https://github.com/nervosnetwork/fiber-scripts/tree/6bfcebfb62f2eee2af2cec881eaa795595268c58/deps) once per approval. It checks the dependency data hash and waits for every child. Selector 0 receives a 65-byte recoverable ECDSA signature. Selector 7 receives a 32-byte x-only key and a 64-byte Schnorr signature. Both receive the digest and a 20-byte key identifier. The compiler checks the declared external invocation. The verifier remains responsible for cryptography. The host separately verifies each signature with libsecp256k1.

## Refusals and replay

The [controls](../src/cpc/controls.rs) check sixteen failures per deployment. Omitting a whole algorithm changes framing and returns 47. Zero proofs, swapped authorities and replay of the previous rotation's incoming proofs return 48. A stale ordinary wallet fails at its Lock with −31. Both current policy keys and the wallet sign the wrong version, unknown algorithm, stale revision, skipped revision and downgrade requests. These fail at the Type with 43, 44 or 45. The harness checks location, executable and exit against both the local node dry run and a separate VM replay.

Session tests also reject a substituted live Cell, a changed verifier, a missing member, premature finalization, duplicate or corrupt responses, cross-mode replay and early wallet delivery. They serialize and resume after every approval and check the opposite collection order. Only live runs establish that the exact witnesses committed and the input was spent. Saved runs reconstruct the signed transactions, recompute deployment hashes, replay VM groups and compare the public records byte for byte.

## Measured costs

[Deployment A](a.json) and [deployment B](b.json) used separate keys and separate local CKB 0.207.0 chains. Each row reports a committed transaction. Both assurance modes reconstruct the same transaction within a deployment. The Type group includes its verifier children. The total adds the ordinary wallet. Independent replay checks both group totals against the node.

| Step | Type cycles A | Type cycles B | Total cycles A | Total cycles B | Budget per transaction |
| --- | ---: | ---: | ---: | ---: | ---: |
| Initialize | 1,443,671 | 1,451,325 | 3,143,712 | 3,207,877 | 3,400,000 |
| Migrate | 2,875,165 | 2,855,003 | 4,605,864 | 4,579,183 | 5,000,000 |
| Enable hybrid | 2,816,960 | 2,834,449 | 4,541,569 | 4,558,741 | 5,000,000 |
| Rotate both | 5,677,959 | 5,654,552 | 7,407,790 | 7,374,686 | 8,000,000 |
| Exercise | 2,847,052 | 2,840,237 | 4,556,333 | 4,549,510 | 5,000,000 |

The Type ELF uses 24,568 bytes against a 25,000-byte budget. It reaches 17,568 observed stack bytes against 32,768 and touches 45,056 guest page bytes. The ECDSA and Schnorr children reach 9,712 and 9,616 stack bytes respectively. These per-image figures do not measure peak host memory. The state Cell retains 1,000 CKB. Each deployment allocated 24,668 CKB for Type code and 151,004 CKB for the external verifier. These are allocated capacities and include a 100 CKB allowance per binary. The [replay script](../replay.sh) enforces the budgets fixed after a pilot run. Two deployments establish reproducibility under these conditions. They do not establish a worst-case bound or a performance improvement over another protocol.
