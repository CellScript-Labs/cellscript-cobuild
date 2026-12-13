# Witness counting in a retained policy helper

[CellScript b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) admits the original [check_material](../../../../src/stream.cell) helper shared by mint and burn. The helper counts witnesses, reads bounded raw bytes and hashes them. The compiler and checker classify the count as a transaction read. The original [E2101 reproducer](../helpers.sh) still runs against 6e4438686.

Run from the repository root with Rust 1.97.1 and Node 22.18.0.

```sh
./research/mixed-bundle/policy/retained/replay.sh
CKB_BIN=/absolute/path/to/ckb ./research/mixed-bundle/policy/retained/replay.sh --fresh
```

The [current replay](compiler.rev) uses [731a4af52](https://github.com/CellScript-Labs/CellScript/commit/731a4af52fe4976ecfc17be14171b5143a96ce5d). The script reconstructs all three sources, uses frozen package locks and independent artifact assurance, regenerates each SDK and verifies the deployment hash, reviewed identities, policy layout, action effects and proof counts. The [inline archive](../) retains its original compiler pin. Rebuilding it here gives the same ELF digest and group measurements. The optional run needs the [pinned node](../../../../node/ckb.rev). It signs a new lifecycle for all three variants and checks the Type groups against the archive with new wallet keys and transaction hashes.

## One holder and two Type groups

Each deployment mints A, burns A and mints B together, then burns B. The single input uses a standard signing Lock. The middle transaction carries both keyed records in a 255-byte WitnessArgs. The other two use 178 bytes each. All three carry the same separate 8,193-byte material. The comparison preserves CSARG and CSPOL encoding. Script keys follow each new deployment.

The four Type columns give CKB-VM cycles per group. Stack and touched guest bytes refer to the Type VM. Wallet verification varies with the signature and is excluded from this table.

| Source | ELF bytes | Stack | ProofPlan records | Mint A | Rotate burn | Rotate mint | Burn B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Inline](../groups.json) | 13,296 | 5,136 | 34 | 189,566 | 190,108 | 191,136 | 188,538 |
| [Count inside helper](shared/groups.json) | 13,384 | 5,392 | 29 | 189,628 | 190,186 | 191,198 | 188,616 |
| [Count in each action](outside/groups.json) | 13,424 | 5,392 | 30 | 189,636 | 190,194 | 191,206 | 188,624 |

All Type groups touched 28,672 guest bytes. Sharing the count saves 40 ELF bytes and eight cycles per group against duplicating it in both actions. Relative to inline code, the shared helper costs 88 ELF bytes, 256 stack bytes and 62 or 78 cycles per group. ProofPlan counts describe record volume. A lower count alone gives no assurance about verification strength.

Each of the [shared](shared/policy.json) and [outside](outside/policy.json) receipts records five controls. Omitting either record returns 25. Re-signing either wrong length returns 5. Changing the last material byte after signing returns −31 in the Lock. Moving the count changes its order relative to the size guard. The simultaneous failure experiment below measures this effect. This fixture demonstrates the native policy mechanism with a wallet Lock. The [Co-Build Lock experiment](../../stream/) has separate coverage.

## Independent wire vectors for 0.40

Run [the byte comparison](wire.mjs) with `node research/mixed-bundle/policy/retained/wire.mjs` from the repository root. It checks twelve signed transactions across the initial and repeat inline archives and the two helper variants. No generated SDK or compiler is loaded.

The expected bytes fix the two magic strings, the little-endian length argument, the two action tags and all record and wrapper offsets. The comparator uses the measured full Type script hashes and the existing wallet signature. Both hash orderings occur. The VM replay separately checks signatures and executes the script groups.

These vectors cover this policy's one-holder layout and its standard 65-byte wallet field. They impose no common wallet format, proof placement or seal size on other protocols. Formal ABI approval remains open.

## Simultaneous failures on a signed rotation

The [inline](overlap/inline/), [shared](overlap/shared/) and [outside](overlap/outside/) directories contain a second series of independently signed lifecycles on the [pinned local node](../../../../node/ckb.rev). The [wire check](wire.mjs) reconstructs 21 committed transactions across all seven lifecycles. It includes both script hash orders.

For each new rotation, the wallet signs three more proposals without the extra material. Two proposals also omit one of the two CSPOL records. The raw transaction stays identical. Each directory retains the node dry-run refusals in `policy.json` and the two isolated Type results per proposal in `overlap.json`. The [replay](../../../../node/src/placement/stream/policy/replay.rs) reconstructs the exact payload and wallet message, verifies the signer, executes each Type independently and checks the first failure of the entire signed proposal. An isolated group can run in this measurement even when the transaction verifier would already have stopped.

| Variant | First Type by hash | No material | Also missing burn record | Also missing mint record |
| --- | --- | ---: | ---: | ---: |
| Inline | Mint | 5 | 5 | 25 |
| Shared helper | Burn | 1 | 25 | 1 |
| Count outside helper | Burn | 5 | 25 | 5 |

The three numeric columns give the transaction exit. A group missing its own record always exits 25 during dispatch. With a matching record, the two count-first variants reject at the count assertion with 5. The shared variant asks for the size of an absent witness before entering the helper, so the read fails with 1. These source programs express different guard orders. The controlled experiment leaves the CSARG and CSPOL bytes for every present record unchanged except for the deployment-specific script keys.

The 18 isolated group measurements report scheduler cycles, including 10,997 for the shared burn and 12,025 for the shared mint when both records are present and material is absent. These costs describe rejected executions. The valid rotation still needs the separate 8,193-byte material. Every recorded refusal was a local dry run.
