# Native signing transcript experiments

These two experiments exercise [CellScript #145](https://github.com/CellScript-Labs/CellScript/issues/145)
at [99f05c375](https://github.com/CellScript-Labs/CellScript/commit/99f05c3753516c0dd2d7020bfcc36b8b8d6aa1b6).
They keep the [original signing study](../../docs/SIGNING_COVERAGE.md) and
[original policy deployment](../mixed-bundle/policy/) intact.

## Digest replay

The [receipt reader](../../node/tests/signing_coverage.rs) resolves historical
transactions, checks pinned SHA-256 values and reruns the original message
and signer comparisons. Among 126 input Lock groups from 91 transactions,
108 have a reconstructed transaction message. They yield 98 distinct
digests. The other 18 groups have separate protocol responsibilities.
Shared digests retain separate signing authorities.

The [VM harness](replay.rs) puts each reconstructed message in the last
witness of a neutral test transaction. It checks the exact packed range,
strict ProofPlan, Rust evaluation, generated TypeScript and CKB-VM execution.
Each expected digest passes. Flipping one bit in the expected value rejects
with exit 5. The SDK also checks a changed domain. Transaction resolution
and message assembly happen on the host. These probes establish native
hash parity on real message bytes. They do not implement the legacy
signing rules on chain.

| Message family | Distinct historical digests |
| --- | ---: |
| CKB default, including the selected Fiber paths | 62 |
| Co-Build SighashAll, SighashAllOnly and OTX | 6 + 2 + 4 |
| SLH-DSA, ML-DSA and Falcon MessageAll | 6 + 12 + 6 |
| **Total** | **98** |

The [54 control vectors](../../docs/signing-vectors.json) add six payloads
in each of nine domains. The combined set uses twelve distinct domain byte
strings. Short ML-DSA and Falcon domains and their padded equivalents share
BLAKE2b parameters. The harness requires distinct descriptor hashes for
different declared lengths even when the cryptographic digests coincide.

### Cost

The [matched budget](BUDGET.md) missed its target. Across all 62 default
domain messages, the explicit personalized operation costs **995 more
fixture cycles and 1,112 additional ELF bytes** than the fixed default
gather on identical inputs. Each operation reads the same one span. The
[152 measurements](measurements.json) report fixture cycles for accepted
transactions, ELF size, SHA-256 identities and descriptor hash. The original pin did
not measure instruction or stack deltas. Actual authorization and legacy
protocol verification costs are outside these neutral fixtures.

### Wallet review and VM costs at the CPC pin

Run `./research/signing-transcript/replay.sh --review` from the repository
root. At the [CPC compiler revision](../signing-stages/cpc/compiler.rev)
the generated wallet review reproduces the Rust descriptor hash, direct
reads and excluded ranges. The [comparison](review.mjs) checks the original
152 records, the SHA-256 of the full trace report and every matched pair.
Find the report under `target/transcript/<compiler revision>/measurements.json`.
The original reproduction command and measurements stay pinned.

All 62 matched Type groups used 369 more instructions, 272 more observed
stack bytes and the same number of touched guest page bytes. The extra
995 cycles split into 717 instruction cycles and 278 scheduling and loading
cycles. Syscall counts and synchronous syscall cycles agree. The observed
1,112 extra ELF bytes and the execution costs miss the [budget](BUDGET.md).
Page coverage measures guest pages touched during execution. It gives no
host memory or concurrent VM peak.

### Default-domain specialization

Run `./research/signing-transcript/replay.sh --optimized` from the repository
root. The [compiler change](https://github.com/CellScript-Labs/CellScript/commit/202614e869501825a016c84fee7f240eda5705e3)
uses the fixed gather for a private 16-byte literal immediately before its
only consuming hash call. The [comparison](optimized.mjs) pins the complete
[earlier traces](review.json) and checks every [new measurement](optimized.json).
The same source, digest descriptor and input bytes drive both evaluations.
For each default-domain input the compiler also builds the direct gather.

| Measure | Explicit domain before | Explicit domain after | Direct gather |
| --- | ---: | ---: | ---: |
| ELF bytes | 11,152 | 10,040 | 10,040 |
| Observed stack bytes | 13,776 | 13,504 | 13,504 |
| Executed instructions above gather | 369 | 0 | 0 |
| Cycles above gather | 995 | 0 | 0 |
| Touched guest page bytes | 28,672 | 28,672 | 28,672 |

All 62 matched cases meet the [budget](BUDGET.md). The optimized and
direct operations emit byte-identical ELF files. Their fixed-domain site
records agree, and a changed domain now fails wallet review. Accepted and
one-bit-wrong digest verdicts agree in CKB-VM. The other 90 records are
unchanged across compiler pins, including their descriptors and measured
execution. This result covers a single packed range per message. General
dynamic assembly, signer authorization and verifier calls have separate
costs.

## Signed policy

The [native policy](receipt.cell) commits to the last 8,193 witness bytes
under the experimental domain `cs-extra-demo-v1`. It checks the extra's
index and length before reading the suffix. The ordinary CKB signer covers
the native entry and the complete extra with its own framing. The Type
checks the personalized digest against receipt data. The generated SDK
recomputes each Type digest on the exact packed transaction. The scheme
uses the ordinary wallet signer and exercises a separate on-chain digest.
It does not exercise the new multi-writer session API.

The [signed transactions](policy.json) ran on [CKB 0.207.0](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea).
[Independent group replay](groups.json) checks signer recovery, every group,
and the sum of their cycles against the node. The policy binds the
[reviewed identity](identities.json) and uses the independent artifact
checker. This step leaves dual ProtocolBundle assurance open.

| Step | First witness bytes | Lock cycles | Mint Type cycles | Burn Type cycles | Total cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mint | 178 | 2,029,552 | 196,182 | — | 2,225,734 |
| Rotate | 255 | 2,002,074 | 197,752 | 196,724 | 2,396,550 |
| Burn | 178 | 2,026,818 | — | 195,154 | 2,221,972 |

A [second deployment](repeat/policy.json) with a fresh test key produced
different transaction IDs and Lock costs. Its [Type traces](repeat/groups.json)
match the first run, including instruction counts, syscalls and stack.

Each Type invocation uses 12,848 peak guest stack bytes. Rotation shares
one CSPOL table between the two groups. In the negative trials a last-byte
change with the old signature fails the Lock at −31. A fresh signature over
the changed extra passes signer recovery and fails the output Type at 5.
Four more signed trials check missing records and incorrect lengths.

## Reproduction

Use Rust 1.97.1, Node 22.18 or later in the 22 series, Git, curl and the
repository's normal build dependencies. Run from the repository root.

```sh
research/signing-transcript/replay.sh
research/signing-transcript/node.sh
CKB_BIN=/absolute/path/to/ckb research/signing-transcript/node.sh --fresh
```

The first command reconstructs and compares all 152 measurements. The
second includes the first command and replays the signed archive. The last
also deploys to a disposable integration chain with a fresh test key.
The optional `GTP_CHECKOUTS` directory may contain local clones for the
[pinned historical receipts](../../docs/signing-corpus.json). Compiler
and SDK mirrors may be set with `CELLSCRIPT_REPO` and `CKB_SDK_REPO`.
Use `replay.sh --record` only for an intentional measurement refresh.
All research code added here uses the repository MIT license.
