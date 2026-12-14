# Co-Build Type demo with full witnesses

The Type demo originated in [0b206cf](https://github.com/cryptape/ckb-transaction-cobuild-poc/commit/0b206cf). The pinned [entry](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-type-demo/src/entry.rs) checks actions only when [fetch_message](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/ckb-transaction-cobuild/src/lib.rs) returns one valid SighashAll. Its scope is a teaching example. It does not authorize spending or verify seals.

The [translation](../src/message.cell) classifies each witness independently, validates the message-first table and seal lengths, walks the ActionVec and matches the full executing Script hash. For each matched action MINT requires no group input and nonempty first output data. BURN reverses these checks. Unrelated actions are ignored. The demo applies these conditions only for a unique valid message. The test includes the reference's behavior for absent messages, other layouts, multiple messages and malformed tables. A stricter policy would change the protocol.

## Measurement

Run `./scripts/check.sh` on Linux x86-64. [The original release build](../scripts/reference.sh) uses Rust 1.71.1, the pinned workspace lock, ckb-std 0.14.3, Molecule 0.7.5, debug assertions enabled by upstream, the RISC-V IMAC target and Clang with an explicit ISA and ABI. Rust remaps Cargo paths to stabilize source locations. The resulting reference SHA-256 is `33732dd40765a017793f4266b30625e2583af5686b5a94fa1b35a9a490c03ce2`. The original auth executable and secp256k1 data belong to the [separate signed experiment](SIGNED_NODE.md).

[The fixtures](../tests/support/messages.rs) build separate transactions for each ELF. Targeted actions name the corresponding executing Type script, so the encoded witness hashes differ. The harness requires equal serialized transaction lengths and checks both the verdict and exact selected Type exit against 0 or 5. It also checks the complete [recorded rows](messages.json) using the [shared measurement definitions](EQUIVALENCE.md) with a 100 million cycle ceiling per run.

All 25 paired examples agreed, with 13 accepts and 12 rejections. A plain MINT used 30,390 original and 9,127 translated group cycles. A plain BURN used 30,382 and 9,143 respectively.

| Program | ELF bytes | Code cell CKB | Accept cycles, sum | Reject cycles, sum | Peak stack bytes | Peak touched bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust | 40160 | 40221 | 345302 | 365830 | 1808 | 585728 |
| CellScript | 4,784 | 4,845 | 104,962 | 110,918 | 2,496 | 16,384 |

The CellScript Type entry has 82 nonblank, non-comment lines, 16 ProofPlan records and zero strict findings with compiler 3a591203. Its stack peak exceeds the reference peak. The tests use always-success Locks and synthetic cells. They establish no consensus inclusion, signature verification, OTX semantics, production equivalence or interoperability with the earlier [Spore schema](SCHEMA_ISSUE.md).

## C compiler control

The [first CI replay](https://github.com/CellScript-Labs/cellscript-cobuild/actions/runs/48956774925) reached the recorded-row comparison with different reference bytes. The [initial local observations](https://github.com/CellScript-Labs/cellscript-cobuild/blob/6bc9a9e756b8eb8655964f0a47974dcd72bce102/docs/messages.json) used system Clang 23.1.5. The reference now compiles C dependencies with Clang 19.1.7 from [Zig 0.14.1](https://ziglang.org/download/0.14.1/release-notes.html). [The installer](../scripts/zig.sh) checks the Linux x86-64 archive digest. [The wrapper](../scripts/riscv-clang) translates the target to freestanding RV64IMAC with LP64. The change preserved every input definition, transaction size, upstream verdict and CellScript observation. The new Rust costs and identities supersede the host-dependent measurements from the original commit. All fields remain subject to exact comparison.
