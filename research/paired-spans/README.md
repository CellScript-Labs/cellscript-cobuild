# Paired transaction ranges on 0.40

Run from the repository root with Node 22.18 or later, the pinned Rust
toolchain, GNU patch, a full CellScript checkout and ckb-sdk-rust v5.1.0.

```sh
research/paired-spans/replay.sh ../CellScript ../ckb-sdk-rust
```

The [driver](driver.rev) verifies the original receipt hashes from ten
repositories and recovers 98 unique messages. Set `GTP_CHECKOUTS` to the
parent of the local translation clones to use their pinned commits.
The [replay](replay.sh) builds each compiler in its own target directory.
The [two](expanded.patch) [patches](paired.patch) change the source
emitted by the historical test harness. They run against archives and
leave the supplied repositories unchanged. To inspect the stored results
alone run `node research/paired-spans/compare.mjs research/paired-spans`.

## What changed

The new spelling keeps each offset next to its length. For example the
explicit [default domain](paired.json) uses the following expression.

```cellscript
ckb::transaction_blake2b_personalized([(start, size)], b"", b"", b"ckb-default-hash")
```

The [baseline build](before.rev) and the [current build](compiler.rev)
use the same paired source. Delaying initialization of the private
length column until its first use saves two guest cycles in each of
152 cases. The ELF length, instruction count, stack and touched pages
are unchanged. See the [baseline](before.json) and [current](paired.json)
measurements.

On the current build the [explicit vectors](expanded.json) still use
the dynamic paired-column form `(offsets, sizes)`. The table shows the
paired literal cost minus the explicit vector cost per case.

| Cases | ELF bytes | Group cycles | Instructions | Peak stack bytes | Touched page bytes |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 62 | 0 | 0 | 0 | 0 | 0 |
| 6 | −768 | −304 | −81 | 0 | 0 |
| 72 | −896 | −356 | −95 | 0 | 0 |
| 12 | −704 | −278 | −74 | 0 | 0 |

All 62 default-domain executables also match the fixed gather byte for
byte. Each of the 152 digests and descriptors agrees with the
[earlier corpus](../signing-transcript/optimized.json). The measurements
cover 12 declared domains and include 54 controls. The generated SDK,
Rust evaluation and CKB-VM agree. A one-bit change to the expected digest
rejects with exit 5. The checker independently verifies the compiled
artifact. The host resolves the original messages. The guest reads the
assembled bytes in a neutral transaction. This isolates hashing costs
and leaves legacy authorization with the original signers and programs.

The [CPC experiment](cpc/README.md) exercises actual signed transactions,
including the external verifier and both SDK assurance modes. See the
[mixed group study](../resolved-coverage/README.md) for a separate check
of input resolution, scope and signing authority.
