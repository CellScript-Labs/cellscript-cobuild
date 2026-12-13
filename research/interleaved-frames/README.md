# Signed receipts with interleaved length prefixes

[The policy](src/main.cell) checks an 8,193-byte extra witness against
a receipt. The ordinary CKB wallet signs its own standard message. Both
Type groups recompute a second digest from the actual packed transaction.
Each action first checks the witness count, position and length. It then
reads the extra in three pieces, including an empty one.

| Order | Offset in extra | Payload bytes | Length before the payload |
| ---: | ---: | ---: | --- |
| 1 | 0 | 128 | 80 00 00 00 |
| 2 | 128 | 0 | 00 00 00 00 00 00 00 00 |
| 3 | 128 | 8,065 | 81 1f 00 00 00 00 00 00 |

The BLAKE2b-256 personalization is `cs-extra-demo-v1`. The empty read
still adds eight bytes. The message contains 8,213 bytes. The digest is
`de680219649c067bc81a7b95b4ec4a7af50d930bf1e3d58a79470eb76bfc9a66`.

The [driver patch](node.patch) constructs a streaming reference and an
independent concatenated preimage. The [SDK check](check-node.mjs)
reconstructs every site using the packed bytes of the signed transaction.
The [checked sites](identities.json) bind a little-endian packed length
at byte zero, the subtraction of 8,193 and a subsequent addition of 128
for the second and third reads. Moving any start by one byte must fail
even when the moved read is empty. Removing the empty read, changing
its framing or swapping the nonempty reads also fails. A payload change
at the first byte of either nonempty piece or at the last byte changes
the digest.

## Measurements on CKB 0.207.0

The [first](first/policy.json) and [second](second/policy.json)
deployments each committed three signed steps. Each rejected two missing
records at exit 25, two wrong lengths at exit 5, stale witness data at
Lock exit -31 and freshly signed changed material at Type exit 5.
Offline replay reconstructs each rejected transaction and checks the first
failing group and code. Each accepted transaction's group costs sum to
its node cycles.

| Operation | First total cycles | Second total cycles | Type cycles | Type instructions |
| --- | ---: | ---: | ---: | ---: |
| Mint | 2,243,092 | 2,230,042 | 197,482 | 121,398 |
| Rotate, mint group | 2,418,353 | 2,450,712 | 199,052 | 122,175 |
| Rotate, burn group | included above | included above | 198,024 | 122,149 |
| Burn | 2,223,547 | 2,220,191 | 196,454 | 121,372 |

Both [first](first/groups.json) and [second](second/groups.json)
runs use a 14,736-byte ELF. Every measured Type group uses 8,256 bytes
of guest stack and touches 32,768 bytes of guest pages. Page coverage
does not measure host memory. Keys, Lock costs and transaction hashes
vary between deployments. Type costs and the four checked operations
agree exactly. The [earlier unframed study](../signing-transcript/)
used a different message and compiler. Its receipts cannot authorize
these transitions.

This experiment exercises a native Type commitment with an ordinary
signer and independent artifact checking. It makes no claim about legacy
Co-Build wire compatibility, a multi-writer session or production use.

## Reproduction

Use Node 22 with TypeScript stripping, the pinned Rust toolchains and
a sibling [ckb-sdk-rust](../mixed-bundle/sdk.rev) checkout (or set `CKB_SDK_REPO`) and
a checkout containing [the compiler commit](compiler.rev). The replay
extracts [the original driver](driver.rev) from this repository's Git
history and applies the reviewed patch in a temporary directory. Fetch
both commits before running from a shallow checkout. The driver keeps
the repository's historical tool dependency for CKB measurements.
The candidate compiler builds the policy, checks the artifact and
generates the SDK from the frozen package.

```sh
./research/interleaved-frames/replay.sh ../CellScript
CKB_BIN=/path/to/ckb ./research/interleaved-frames/replay.sh ../CellScript --fresh
```

Use [the pinned node](../../node/ckb.rev) for the second command. It
also runs two new isolated deployments. Both commands compare the
archived traces exactly. Set `FRAMES_CACHE` to move the Cargo caches
outside this checkout.
