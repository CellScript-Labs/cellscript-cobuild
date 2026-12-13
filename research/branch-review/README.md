# Selecting a CPC caller when proof bytes change

The [policy](policy/src/main.cell) gives the signer a case where digest
equality cannot identify the executed path. It reads the four bytes at
offset 24 of the second witness when available. A zero word takes the
first path and a nonzero word takes the second. Both paths sign the same
raw transaction under the same Type identity and personalization. Both
require all of the existing signature checks. The branch serves only as a
test of caller selection. A zero word is never proof of a missing signature.

This is a separate research deployment of the [framed policy](../framed-cpc/).
The changed ELF changes the Type identity and the messages the keys sign.
The external ECDSA and BIP340 verifier stays fixed. The policy still
requires approval from every incumbent and every incoming authority.

## Independent observations

The [driver](callers.patch) parses the concrete WitnessArgs lock and chooses
a site before the Type executes. On the first probe it sees a zero-filled
proof. After signing, both the next probe and the final transaction carry
the first participant's real key. The generated SDK checks both possible
messages. A separate machine observer locates the expected call in the
lowering record and checks the returned digest. The [Rust adapter](https://github.com/CellScript-Labs/CellScript/tree/f5323133c9883b939f29c9a852b5a6f6928468fa/crates/cellscript-ckb-adapter/src/protocol_bundle/signing/cpc)
finishes its own trace against the first policy request, even when the
current request belongs to the wallet.

Each trial checks 76 requests before dispatch and 22 signed candidates.
Every dispatch also reruns the identical probe with the other expected
caller. All 76 must fail despite identical digests and verifier calls.
A site outside the program must fail before execution. For every signed
candidate, replaying a valid report without its trace must fail. Retaining
the trace beyond the observer's return must fail too. These controls run
locally. They are separate from the 22 rejected node transactions per trial.

| Evidence | First deployment | Second deployment |
|---|---|---|
| Deployment, five transitions and node controls | [A](a.json) | [B](b.json) |
| Requests before dispatch | [A](a-preflight.json) | [B](b-preflight.json) |
| Measured Type calls | [A](a-calls.json) | [B](b-calls.json) |
| Signed reviews | [A](a-signed.json) | [B](b-signed.json) |
| Selected and executed sites | [A](a-execution.json) | [B](b-execution.json) |

## Cost boundary

The [guest comparison](check-guests.sh) builds the original and branched
sources with both compiler pins and both assurance modes. For each fixed
source the permitted ELF difference is zero bytes. It verifies the
independent artifacts and checks every [pinned executable hash](guests.sha256)
against the parent images in the trials. The original Type uses 23,600
bytes and the branched Type uses 24,424. Adding the branch costs 824 bytes.
The host-side review change preserves every guest byte for both sources.

Fresh deployments have different outpoints and keys. Their cycle counts
describe the measured transactions. They cannot isolate a compiler speedup.
The verifier calls, stack peaks, touched pages, syscalls and instruction
counts are recorded per image in the transaction files. The [original
budgets](../framed-cpc/budgets.json) apply to both new trials. The cost of
running extra local checks is outside the guest cycle measurements.

### Four-approval rotation

These measurements use full reservations and independent assurance.
The local sum covers four approval probes and one wallet probe.
It excludes deliberate negative controls. Each child row sums instruction
cycles and synchronous syscall cycles for that invocation. The group
also pays for the parent, loading and scheduling.

| Measurement | First deployment | Second deployment |
|---|---:|---:|
| Five local Type probes, cycles | 38,926,861 | 38,904,080 |
| Signed Type group, cycles | 14,999,014 | 14,995,562 |
| Complete signed transaction, cycles | 16,716,314 | 16,762,310 |
| Parent instructions | 62,812 | 62,825 |
| Parent stack, bytes | 17,872 | 17,872 |
| Touched parent memory, bytes | 45,056 | 45,056 |
| Outgoing ECDSA verifier, cycles | 3,773,854 | 3,765,801 |
| Outgoing BIP340 verifier, cycles | 3,404,975 | 3,405,002 |
| Incoming ECDSA verifier, cycles | 3,755,033 | 3,759,598 |
| Incoming BIP340 verifier, cycles | 3,405,024 | 3,404,997 |

Both deployments observed entry 76984. In each trial 22 probes returned
to 74188 and 76 executions returned to 74824. The two sites yielded the
same digest for each transition. The caller changed after the first
approval in all five transitions.

## Reproduce

Use Rust 1.97.1 with riscv64imac-unknown-none-elf, Node 22.18+ and Git
histories containing the [compiler](compiler.rev), [harness](harness.rev),
[control](control.rev) and [SDK](../signing-stages/sdk.rev) revisions.
Run from this repository's root.

```sh
research/branch-review/check-guests.sh /path/to/CellScript /path/to/ckb-sdk-rust
research/branch-review/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The second command validates [ten file hashes](receipts.sha256) and
compares the reproduced receipts byte for byte. For two new trials prepare
the [pinned checkout](../../node/ckb.rev) at `.deps/ckb`, set `CKB_BIN`
to its executable and append `--fresh` to the replay command. The script
prints the location of the new receipts under `CPC_CACHE` or
`target/branch-review`. Fresh keys and outpoints change the files.

The observer requires a complete trusted VM execution and authentic
dependencies. A probe cannot predict which path a future signature will
take. Recheck after each change and independently verify the final
transaction, every active Script group and the live policy state.
