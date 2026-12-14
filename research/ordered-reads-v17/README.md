# CPC wallet replay with observed transaction reads

[The independent checker](https://github.com/CellScript-Labs/CellScript/tree/27b89df694915a3351de506368dbe6c7b9b6eb80/crates/cellscript-artifact-checker/src/transcript/execution)
now checks the actual transaction reads between a signing helper's entry
and return. It compares each requested offset and length, syscall result,
remaining length and copied bytes with the packed transaction. This check
runs in the host VM observer. A trusted runner supplies each VM step.

## Scope and results

The [pinned wallet driver](../wallet-v17/) ran on two new local chains.
Each committed initialization, migration, hybrid authorization, rotation
and exercise. Each rejected 21 Type changes and one stale wallet signature
at the expected location with the expected program and exit. The observer
checked 49 calls per admission mode on each chain. The [first](a-execution.json)
and [second](b-execution.json) records retain the resolved descriptors,
digests and transaction identities for these 196 calls. The driver also
checked 32 proofs and 96 changes to identity, digest or length.

[The comparison](compare.mjs) checks the same call paths and outcomes as
the preceding wallet trial. The transactions and deployment hashes differ.
The driver reconstructs each request and digest on its own transaction.
All ten committed Type runs retained the same 24,448-byte executable,
17,872-byte peak stack and per-syscall counts, including seven transaction
loads per Type execution. That count covers the entire Type. It includes
reads outside the signing helper. The host checks add no guest instructions.

## Reproduce

Use a full clone with the node sources, Rust toolchain, Node version and
SDK checkout described in the [wallet setup](../wallet-v17/README.md#reproduction).
The compiler checkout must contain the [recorded commit](compiler.rev).

```sh
./research/ordered-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust
```

Set `CKB_BIN` to the pinned integration binary and append `--fresh` for
new deployments. The script unpacks the [driver revision](driver.rev) in
a private checkout. It uses the original wallet policy and verifier and
replaces the compiler pin and receipts there. The archived signed bytes
and VM records support replay for this policy. They do not authorize
production deployment or cover arbitrary policies that select signers
based on the contents of a proof.
