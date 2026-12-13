# Witness counting in a retained policy helper

[CellScript b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) admits the original [check_material](../../../../src/stream.cell) helper shared by mint and burn. The helper counts witnesses, reads bounded raw bytes and hashes them. The compiler and checker classify the count as a transaction read. The original [E2101 reproducer](../helpers.sh) still runs against 6e4438686.

Run from the repository root with Rust 1.97.1 and Node 22.18.0.

```sh
./research/mixed-bundle/policy/retained/replay.sh
CKB_BIN=/absolute/path/to/ckb ./research/mixed-bundle/policy/retained/replay.sh --fresh
```

The script reconstructs all three sources, uses frozen package locks and independent artifact assurance, regenerates each SDK and verifies the deployment hash, reviewed identities, policy layout, action effects and proof counts. The [inline archive](../) retains its original compiler pin. Rebuilding it here gives the same ELF digest and group measurements. The optional run needs the [pinned node](../../../../node/ckb.rev). It signs a new lifecycle for each helper variant and checks the Type groups against the archive with new wallet keys and transaction hashes.

## One holder and two Type groups

Each deployment mints A, burns A and mints B together, then burns B. The single input uses a standard signing Lock. The middle transaction carries both keyed records in a 255-byte WitnessArgs. The other two use 178 bytes each. All three carry the same separate 8,193-byte material. The comparison preserves CSARG and CSPOL encoding. Script keys follow each new deployment.

The four Type columns give CKB-VM cycles per group. Stack and touched guest bytes refer to the Type VM. Wallet verification varies with the signature and is excluded from this table.

| Source | ELF bytes | Stack | ProofPlan records | Mint A | Rotate burn | Rotate mint | Burn B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Inline](../groups.json) | 13,296 | 5,136 | 34 | 189,566 | 190,108 | 191,136 | 188,538 |
| [Count inside helper](shared/groups.json) | 13,384 | 5,392 | 29 | 189,628 | 190,186 | 191,198 | 188,616 |
| [Count in each action](outside/groups.json) | 13,424 | 5,392 | 30 | 189,636 | 190,194 | 191,206 | 188,624 |

All Type groups touched 28,672 guest bytes. Sharing the count saves 40 ELF bytes and eight cycles per group against duplicating it in both actions. Relative to inline code, the shared helper costs 88 ELF bytes, 256 stack bytes and 62 or 78 cycles per group. ProofPlan counts describe record volume. A lower count alone gives no assurance about verification strength.

Each of the [shared](shared/policy.json) and [outside](outside/policy.json) receipts records five controls. Omitting either record returns 25. Re-signing either wrong length returns 5. Changing the last material byte after signing returns −31 in the Lock. Moving the count changes its order relative to the size guard. The sample leaves priority for simultaneous malformed inputs open. This fixture demonstrates the native policy mechanism with a wallet Lock. The [Co-Build Lock experiment](../../stream/) has separate coverage.

## Independent wire vectors for 0.40

Run [the byte comparison](wire.mjs) with `node research/mixed-bundle/policy/retained/wire.mjs` from the repository root. It checks twelve signed transactions across the initial and repeat inline archives and the two helper variants. No generated SDK or compiler is loaded.

The expected bytes fix the two magic strings, the little-endian length argument, the two action tags and all record and wrapper offsets. The comparator uses the measured full Type script hashes and the existing wallet signature. Both hash orderings occur. The VM replay separately checks signatures and executes the script groups.

These vectors cover this policy's one-holder layout and its standard 65-byte wallet field. They impose no common wallet format, proof placement or seal size on other protocols. Formal ABI approval remains open.
