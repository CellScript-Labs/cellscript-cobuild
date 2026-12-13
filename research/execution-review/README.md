# Which CPC digest did the Type compute?

The [previous replay](../checked-dispatch/) checked the program, verifier
arguments and signing order. This run also checks the exact helper entry,
its return address, the bytes read by the guest and its returned digest.
It uses the [execution checker](https://github.com/CellScript-Labs/CellScript/tree/4a38eb910dac076575e04b1492162131a95ec67a/crates/cellscript-artifact-checker/src/transcript/execution)
on the same parent VM steps as the application observer.

Two independent CKB development chains each accepted a deployment and five
signed transitions. Each refused 22 controls. Both assurance modes reproduce
the same 23,600-byte Type and the same verifier as the previous experiment.

| Per chain | Calls | Expected Type exit | First trial | Repeat |
|---|---:|---:|---|---|
| Next policy proof missing | 54 | 48 | [Requests](a-preflight.json) | [Requests](b-preflight.json) |
| Policy complete, wallet next | 22 | 0 | [Dispatch](a-calls.json) | [Dispatch](b-calls.json) |
| Fully signed candidate | 22 | 0 | [Signed](a-signed.json) | [Signed](b-signed.json) |
| Checked parent VM observations | 98 | Varies | [VM](a-execution.json) | [VM](b-execution.json) |
| Node results and transactions | 5 transitions | 0 | [Chain A](a.json) | [Chain B](b.json) |

The 98 observations cover the first three rows together. Each run sees five
distinct message digests at site 0, entry 76164 and return 74004. The
[driver](observe.patch) rejects a Lock role for this Type. It uses the first
policy request to check the Type even when the next signer is the wallet,
which signs a different message. The same check runs after restoring and
extending a partially signed rotation. The [comparison](check.mjs) also
matches the independently recorded packed transaction and exit per call.

## Cost and limits

Under independent assurance with full reservations, the four policy probes
and one wallet probe for rotation consumed 38,906,595 and 38,916,493
simulated Type cycles in total. The signed node transactions cost 16,731,290
and 16,747,491 cycles respectively across all groups. Repeated local
executions add work for the signer. Their cycles are separate from the
submitted transaction. Host observation time is outside both measurements.

This check relies on an authenticated VM and complete step coverage. A
successful probe cannot predict the path of a program that branches on
the eventual proof bytes. Always repeat the check for the signed transaction
and run the ordinary group checks. These trials cover the pinned policy
and local development chains only.

## Reproduce

Use Rust 1.97.1 with the riscv64imac-unknown-none-elf target, Node 22.18+
and Git histories containing the [compiler](compiler.rev), [observer](observer.rev)
and [SDK](../signing-stages/sdk.rev) commits. From the repository root run

```sh
research/execution-review/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The script verifies [ten checksums](receipts.sha256), rebuilds the programs,
checks the two generated SDKs and compares all ten files byte for byte.
Replay uses recorded transactions. For two new trials prepare the [pinned
CKB checkout](../../node/ckb.rev) at `.deps/ckb`, set `CKB_BIN` to its
executable and append `--fresh`. New results go under `CPC_CACHE` or
`target/execution-review`. Fresh keys and outpoints change the receipts.
