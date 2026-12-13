# Cryptographic Policy Cell signing

This native [CellScript #145](https://github.com/CellScript-Labs/CellScript/issues/145) experiment follows one policy through five transactions. The policy retains its identity while the set of authorized keys changes. It uses two classical algorithms on secp256k1. The experiment makes no post-quantum, production custody or historical Co-Build compatibility claim.

## Reproduce

Use Rust 1.97.1 and Node 22.18 or newer from the repository root. The first command checks public records without starting a node. The second creates two disposable chains with fresh keys and requires the integration binary at the [pinned CKB revision](../../../node/ckb.rev). It writes new records to `target/cpc/<compiler revision>/fresh-{e,f}.json`. The program does not save private keys.

```sh
./research/signing-stages/replay.sh --cpc
CKB_BIN=/absolute/path/to/ckb ./research/signing-stages/replay.sh --cpc --fresh
```

The script checks out the [compiler and adapter](../../signing-transcript/optimized.rev), [Rust SDK](../sdk.rev) and [Fiber verifier](../fiber.rev) by commit. It compiles the [Type](src/main.cell) twice and requires identical ELF bytes, zero strict ProofPlan issues and both spawn and wait effects. [Recipe admission and ProtocolBundle materialization](../src/bundle.rs) use compiled source for Developer and the independently checked bundle for Architect. The [session](../src/cpc.rs) requires identical signed bytes across both modes. [Generated TypeScript](check.mjs) reproduces the entry, descriptor, direct coverage and digest for every step.

## What happens when a seal changes size

[Deployments A and B](#measured-costs) used the [original compiler](compiler.rev) with full-width placeholders. [Deployments C and D](#compact-and-full-width-preparations) used the [resizing adapter](reframed.rev). [E and F](#partial-rotation-extension) use the [fixed-domain compiler](../../signing-transcript/optimized.rev). The saved replay reconstructs all six records and enforces each pair’s original compiler identity. All three builds emit the same Type ELF. The [original experiment](https://github.com/CellScript-Labs/cellscript-cobuild/tree/eb756b1a847ce9b97dd7bdf27abf6123f271d1cc/research/signing-stages/cpc) retains its own build command and pins.

The main comparison uses four preparations per transaction. Both Developer and Architect start from one zero byte per policy approval, then repeat with a full-width zero placeholder for each proof. These are separate preparations with distinct session identities. The authorized widths come from the state and verifier contracts. The adapter replaces only the allocated lock ranges and re-encodes their containing witness. The wallet requests a length-framed read of witness 1. After the last policy signature, the harness compares the resolved prefix, exact extra and digest against its own wallet implementation. A response carrying the unsigned digest fails. Both collection orders must reproduce the same final transaction. The node receives that transaction once.

| Operation | Compact lock bytes | Final lock bytes | Final witness bytes | Increase in packed transaction bytes |
| --- | ---: | ---: | ---: | ---: |
| Initialize | 1 | 65 | 85 | 64 |
| Migrate, enable hybrid or exercise | 2 | 161 | 181 | 159 |
| Rotate both | 4 | 322 | 342 | 318 |

Only the unsigned preparations differ in size. The signed bytes, on-chain work and deployment identity agree within each comparison. The final width of each proof is fixed by its algorithm. Variable-width proof encodings need their own verifier contract.

## Partial rotation extension

In [deployment E](e.json) and [deployment F](f.json), the [extension test](../src/cpc/extension.rs) constructs a separate preparation during joint rotation. Both assurance modes run the following sequence.

1. Reserve 65, 96, 65 and 1 bytes for the four approvals. Collect all policy proofs and save the responses before the wallet signs.
2. Restore the responses by verification. Prepare the same transition with a 96-byte reservation for the last approval. Direct import fails. An explicit refusal to reuse approvals carries none over.
3. Compare assurance modes, raw bytes and the full result of resizing the final reservation. Only this change from 227 to 322 bytes in the unsigned lock is permitted. The first three approvals survive verification under new request identities.
4. Reject the old fourth response even though its digest still matches. Request that approval again, then request the wallet signature against the final witness. Require the same final signed bytes as both complete preparations and verify all groups.

Fresh runs obtain responses from local test signers. Saved runs extract the approved bytes from the transaction and replay the same request checks. A new request can yield the same deterministic signature. This experiment does not authorize extra inputs, output edits or a change of signer policy. The host checks are separate from the sixteen node refusal controls per deployment.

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

The Type ELF uses 24,568 bytes against a 25,000-byte budget. It reaches 17,568 observed stack bytes against 32,768 and touches 45,056 guest page bytes. The ECDSA and Schnorr children reach 9,712 and 9,616 stack bytes respectively. These per-image figures do not measure peak host memory. The state Cell retains 1,000 CKB. Each deployment allocated 24,668 CKB for Type code and 151,004 CKB for the external verifier. These are allocated capacities and include a 100 CKB allowance per binary. The [replay script](../replay.sh) enforces the budgets fixed after a pilot run. These samples do not establish a worst-case bound or a performance improvement over another protocol.

### Compact and full-width preparations

[Deployment C](c.json) and [deployment D](d.json) used fresh keys and separate chains. The same ELF, verifier, stack and transaction budgets applied. Each of the ten transactions committed. The node and VM agreed on the 32 additional refusals. The measured variation includes different signed messages and signer keys.

| Step | Type cycles C | Type cycles D | Total cycles C | Total cycles D |
| --- | ---: | ---: | ---: | ---: |
| Initialize | 1,441,770 | 1,444,881 | 3,145,064 | 3,189,561 |
| Migrate | 2,834,422 | 2,839,109 | 4,567,057 | 4,549,838 |
| Enable hybrid | 2,844,176 | 2,883,473 | 4,567,873 | 4,608,202 |
| Rotate both | 5,689,453 | 5,652,371 | 7,421,105 | 7,369,523 |
| Exercise | 2,835,194 | 2,849,479 | 4,565,966 | 4,576,506 |

### Extension trials

Both fresh deployments followed the existing transaction budgets. Their ten signed transitions committed and the node reproduced 32 refusals. Across A through F the totals are 30 committed transitions and 96 refusal controls. Deployment transactions are counted separately.

| Step | Type cycles E | Type cycles F | Total cycles E | Total cycles F |
| --- | ---: | ---: | ---: | ---: |
| Initialize | 1,448,998 | 1,461,319 | 3,155,823 | 3,167,668 |
| Migrate | 2,848,260 | 2,841,167 | 4,564,809 | 4,546,538 |
| Enable hybrid | 2,876,057 | 2,837,597 | 4,580,341 | 4,544,018 |
| Rotate both | 5,689,372 | 5,652,081 | 7,422,236 | 7,388,560 |
| Exercise | 2,864,626 | 2,846,507 | 4,601,356 | 4,577,463 |
