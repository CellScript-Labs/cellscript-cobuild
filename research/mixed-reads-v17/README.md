# Two signing profiles on one packed burn

The [mixed signing study](../mixed-signing-v17/README.md) established what
the two owners approved. This replay uses [CellScript 88c25a0f](https://github.com/CellScript-Labs/CellScript/commit/88c25a0f9511b1ae1329a76b8d86f34b1320374c)
to check what the deployed Lock programs actually read. The [fresh local
chain](receipts/mixed.json) committed a mint and a burn. Both generated
SDKs reproduced the final packed bytes, including all three witnesses.

## Isolating each owner's signature

The [burn](receipts/burn-coverage.json) has a 133-byte WitnessArgs at input
0, an 81-byte Co-Build head at input 1 and a 44-byte extra at index 2.
The standard Lock hashes the transaction hash, its table with the 65-byte
seal zeroed at offset 20, and the extra. The original Co-Build Lock
includes the resolved inputs and the extra. For the same 44 bytes, the
standard Lock prefixes a little-endian u64 length and Co-Build uses u32.
The application checks that the native input type equals the extra.

The node's `stale standard seal` control replaces the entire table. It
also changes the input type and the standard digest. The [additional VM
control](attach.rs) replaces only the seal. For either isolated seal
replacement the packed hash changes, the raw transaction hash stays
fixed and both ordered messages and digests stay fixed.

| VM control | Standard Lock | Co-Build Lock |
| --- | ---: | ---: |
| Approved burn | 0 | 0 |
| Standard seal only | -31 | 0 |
| Co-Build seal only | 0 | 5 |

The full VM verification of the extra control also failed at
`Inputs[0].Lock`. The [six node refusals](receipts/mixed.json) include
three Lock failures and three Type failures. A standard-only dry run
passed. The [cycle receipts](receipts/mixed-groups.json) record 3,065,789
cycles for mint and 4,802,052 for burn, including 3,092,120 for Co-Build,
1,705,064 for the standard Lock and 4,868 for the Type on burn.

## Scope of the observations

The [counts](receipts/summary.json) cover one deployment. A group is one
Lock execution on one candidate, including peer groups replayed separately
when whole-transaction verification could stop early. The archived
deployment reproduced these counts.

| Lock | Groups | Refused | Guest calls | Message updates | Altered traces refused |
| --- | ---: | ---: | ---: | ---: | ---: |
| Co-Build | 9 | 2 | 259 | 48 | 108 |
| Standard secp256k1 | 7 | 2 | 82 | 20 | 84 |
| Total | 16 | 4 | 341 | 68 | 192 |

* The [observer](../guest-reads-v17/guest.rs) matches each exit and cycle
  count to uninstrumented group execution. The [delivery checks](../guest-reads-v17/delivery.rs)
  resolve each pinned image uniquely by SHA-256 and check the scanned
  dependency hashes. Co-Build maps the auth library. The standard Lock
  verifies directly. Both read the pinned curve table.
* [Reconstruction](../guest-reads-v17/rebuild.rs) checks source, offset,
  length, status and delivered bytes in order, including the zero-length
  probes for input count. It verifies the signer using the reconstructed
  message. The [observations](receipts/reads.jsonl) cover syscall delivery.
  Internal writes to guest hash state remain outside this measurement.
* The [audit](audit.mjs) joins five independent message reviews across
  mint, burn and reversed input order to the corresponding observations.
  It checks the packed identity, group, descriptor, updates and digest,
  plus the Lock ELF and cycles for the two committed transactions.

## Reproduce

Use full Git checkouts, Rust 1.97.1, Node 22.18 or newer and the [pinned
SDK](../mixed-bundle/sdk.rev). Follow the [node prerequisites](../../docs/SIGNED_NODE.md#reproduce).
Run from the Co-Build repository root.

```sh
./scripts/prepare.sh --node
./scripts/reference.sh
./research/mixed-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust
./research/mixed-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust --archive
CKB_BIN=/path/to/ckb ./research/mixed-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust --fresh
```

The [script](replay.sh) stages the [pinned driver](driver.rev) and
[compiler](compiler.rev) from Git. The patches attach the host observer
in a temporary directory. The default verifies the [published receipts](receipts/receipts.sha256)
and compares the regenerated observations byte for byte. `--archive`
checks the earlier mixed transaction set against [its hashes](archive.sha256).
`--fresh` starts a disposable integration chain and writes new receipts
under `MIXED_CACHE`. Transaction identities can change on a fresh chain.
