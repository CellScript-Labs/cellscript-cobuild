# Wallet review of Co-Build and mixed Lock groups

Build `cellc` from the CellScript commit in [compiler.rev](compiler.rev).
Use Node 22.18 or later and a checkout containing [fixtures.rev](fixtures.rev).
Run from the repository root with an absolute compiler path.

```sh
CELLC=/absolute/path/to/cellc research/wallet-coverage/replay.sh
```

The script exports the source and signed evidence at the pinned revision to
a temporary directory. It builds the message action with both assurance
settings, checks byte equality, verifies the independent artifact and
generates a TypeScript package from each sidecar. No RPC server or network
access is needed. The local serializer packs the RPC records and locates
the previous outputs by OutPoint. The package computes the signing digest
with `reviewResolvedLockMessage`.

[Mixed groups](../resolved-coverage/) compares the full trace for each
review of mint, burn and a rejected transaction with reversed witness
placement. [Segments](../segment-coverage/) covers both implementations,
including rotation, payment without a message and settlement with prefix,
retained and suffix roles. The expected Lock hashes in [owners.json](owners.json)
follow the order of the archived coverage rows. Each was taken from the
serialized Lock Script of the first group input. Treat these pins and the
profile selection as trusted wallet policy. The test compares the digest,
descriptor, packed hash, input group, omissions and number of updates.

Five complete Rust traces and twenty segment records matched. Sixty changes to signer, OutPoint or personalization were detected in each mode.

This is a host review of historical transactions. Their original binaries,
node results and signature checks remain attached to the original studies.
A live wallet must authenticate the previous outputs and select the signer
and profile independently. This test supplies neither chain provenance for
arbitrary RPC data nor an on-chain verifier.
