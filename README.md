# Transaction Co-Build in CellScript

**Experimental research.** A partial translation with 9 CellScript CKB-VM scenarios. Paired original-binary replay is outstanding. Do not use these artifacts to control funds.

| Reference | Identity |
| --- | --- |
| Original project | [cryptape/ckb-transaction-cobuild-poc](https://github.com/cryptape/ckb-transaction-cobuild-poc) at [`e29514f9b1206b40f2bbc7b97e86c6f35373b0b0`](https://github.com/cryptape/ckb-transaction-cobuild-poc/tree/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) |
| Original authors | Cryptape, including xjd, Mohanson and Quake Wang · [Full upstream history](https://github.com/cryptape/ckb-transaction-cobuild-poc/commits/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) |
| Upstream license | No repository-wide license found at this pin |
| New implementation | [MIT](LICENSE) · [Attribution and scope](NOTICE.md) |
| Compiler | [CellScript `1f465296`](https://github.com/CellScript-Labs/CellScript/commit/1f465296582894c0269e890a6fd05c8f9fc1e1b8), Edition 2027, authoring v14 |

## Maintainer Invitation

This repository is an independent CellScript implementation of the original protocol, developed as part of the CellScript Grand Translation Programme.

We warmly invite the original authors and maintainers to claim this implementation, contribute to its development, or take over its long-term maintenance. Should the original team wish to adopt the project, we would be happy to arrange maintainer access, hand over maintenance responsibilities and, where mutually agreed, transfer the repository to their preferred GitHub organisation.

We would also be happy to continue supporting the implementation through improvements to CellScript, its compiler and associated developer tools.

Until such an arrangement is established, this repository remains an independent research implementation. It does not imply endorsement by or affiliation with the original protocol team.

## What runs today

The Type demo validates each matched action. The test places the selected action data in raw witness zero. MINT requires no group input and nonempty first group output data. BURN reverses those roles. Extra outputs are allowed on mint.

[CellScript source](src/main.cell) · [Original entry](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-type-demo/src/entry.rs) · [Evidence and limits](docs/EQUIVALENCE.md) · [CellScript feedback](CELLSCRIPT_FEEDBACK.md)

The projection starts after message decoding and Script hash matching. Whole-message traversal, missing messages, SighashAll, seals, ordered partial transactions and both Lock demos still need original ABI replay.

## Reproduce

On Linux x86-64, install Git, Bash, Rust via rustup, a C toolchain and standard build tools. The first run needs network access.

```bash
rustup toolchain install 1.97.1 --profile minimal
./scripts/check.sh
```

The script prepares pinned source dependencies locally and runs locked Cargo builds and tests. No sibling CellScript checkout is required. The build writes RISC-V ELF, metadata, lowering records and source maps to `target/artifacts` and passes all four to the independent checker. The replay writes `target/measurements.json` and checks it against the [recorded rows](docs/measurements.json). See [handover notes](docs/HANDOVER.md) before changing a pin.
