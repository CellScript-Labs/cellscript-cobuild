# Transaction Co-Build evidence · 2026-12-15

For the complete set of three PoC entries see [signed Lock and Type replay](LOCKS.md).

## Reference and coverage

[Upstream revision](https://github.com/cryptape/ckb-transaction-cobuild-poc/tree/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0) · [Entry source](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-type-demo/src/entry.rs) · [Entry history](https://github.com/cryptape/ckb-transaction-cobuild-poc/commits/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-type-demo/src/entry.rs)

This reference is a proof of concept. Treat the pinned message and witness formats as revision-specific.

The Type demo validates each matched action. The test places the selected action data in raw witness zero. MINT requires no group input and nonempty first group output data. BURN reverses those roles. Extra outputs are allowed on mint.

The proof of concept contains Rust contracts, a separate message library, Molecule schemas and a client dApp. The raw four-byte experiment covers only the demo predicate.

## Complete message experiment

The [25 paired examples](MESSAGES.md) include the upstream program, Script matching and full SighashAll witnesses. See also the [schema version issue candidate](SCHEMA_ISSUE.md).

## Earlier single-action experiment

Run `./scripts/check.sh` on Linux x86-64. The pinned compiler is `ff66ab05`, Rust is 1.97.1. Cargo.lock selects ckb-testtool 1.1.1, ckb-script 1.1.0 and ckb-vm 0.24.14. [The fixture](../tests/replay.rs) constructs deterministic cells, code dependencies and witnesses. It checks whole-transaction Script verification and independently replays the selected Type group. Reports require equal scheduler and traced cycles and exits, and verify the exact executing ELF by SHA-256. Each group has one VM and a 100,000,000-cycle measurement ceiling.

This is a CellScript-only predicate experiment. Expected verdicts come from reading the named upstream branch. Original-ELF results are absent. The fixture uses an auxiliary Type group to exercise these rules, and always-success Locks for isolation. Synthetic input and output counts refer to the selected group. Script verification here excludes node-level capacity balance, signature and deployment checks.

[Recorded rows](measurements.json) contain 9 cases with 3 expected accepts and 6 expected rejections. The test checks all rows against the tracked results. The CellScript source has 16 physical lines excluding blanks and full-line comments. Source length does not measure development time.

| Program | ELF bytes | Code cell CKB | Accept cycles, sum | Reject cycles, sum | Peak stack bytes | Peak touched bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CellScript | 2,256 | 2,317 | 10,450 | 17,734 | 1,488 | 12,288 |

The stack measurement is maximum displacement after argv setup. Touched memory counts distinct 4 KiB guest pages including initialization and syscalls. Neither is host RSS or a worst-case bound. The code cell estimate uses CKB occupied capacity for the measured bytes, a Lock with 20 argument bytes and no Type. It excludes transaction fees and upgrade infrastructure. The measurements cover only the listed inputs. A relative speed or size comparison requires the matching original program.

## Acceptance boundary

The earlier projection starts after message decoding and Script hash matching. The paired test covers message selection. The [signed lifecycle](SIGNED_NODE.md) adds two active Type groups, signature verification by the original Locks and an OTX control. Both Lock translations remain outstanding.

The independent checker admits structural artifact evidence. Strict ProofPlan issue counts are metadata checks. Review context reads, lifecycle effects and process effects in `target/artifacts/*.elf.meta.json`. No Developer or Architect ProtocolBundle acceptance, production authorization, audit or mainnet identity is claimed. A new ELF can change the code hash, Script group identity, dependency path and signing message. A synthetic script hash is fixture-specific. See the [handover checklist](HANDOVER.md).
