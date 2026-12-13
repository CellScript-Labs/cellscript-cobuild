# How the SDK checks a CPC signature request

Two independent CKB 0.207.0 development chains each committed a deployment
and five signed transitions. Both nodes rejected all 22 controls per
chain. The [adapter at 8774afd8b](https://github.com/CellScript-Labs/CellScript/tree/8774afd8b3b11b3ab63a8bba7bd7d4ddbe635fd4/crates/cellscript-ckb-adapter/src/protocol_bundle/signing/cpc)
reviewed 108 requests for policy approvals, 44 wallet requests and
44 fully signed candidates across these trials. Many local checks refer
to the same submitted transaction.

## Which program and which signer

The [previous experiment](../preflight-cpc/) assembled a probe in the
application. The [updated driver](sdk.patch) now gives the SDK a resolved
single-Cell transition, the signing session and the request. The SDK
reconstructs the plan and builds a private copy of the transaction.
It preserves earlier approvals and fills remaining fields with
correctly framed zero proofs. The Type must reach the next verifier in
order and fail at that proof with exit 48.

The [observer bridge](review.rs) supplies the actual Type execution from
the [instrumented VM](../executed-cpc/watch.rs). The observer authenticates
the loaded programs. The adapter checks the packed transaction, Script,
hash input and each invocation including the algorithm, digest, key and
proof. It rejects a stale request, a premature claim that signing has
finished and a changed proof hash. A forged observation from an untrusted
host is outside this experiment.

The standard wallet comes last. Its request uses the SDK's
`secp_wallet_transcript` and the actual approval lengths. The complete
Type must pass before dispatch. After signing, the packed transaction
changes. The [comparison](check.mjs) requires each signed execution to
match the corresponding final observation, including ordered verifier
calls and Type cycles. It also checks the unchanged policy digest and a
different transaction hash from the wallet probe. Final authorization
still requires signature verification and execution of all Script groups.
A rejection on a zero proof gives no authority to sign and cannot predict
a different policy that branches on signature bytes.

Both assurance modes use compact and full reservations. Rotation also
exercises restoration and extension of a partially signed session. Each
trial records 76 checks before dispatch and 22 signed reviews across
initialization, migration, hybrid use, rotation and subsequent use.

| Evidence | First trial | Repeat |
| --- | --- | --- |
| Node receipts and rejected controls | [a](a.json) | [b](b.json) |
| Before dispatch | [a](a-preflight.json) | [b](b-preflight.json) |
| Signed reviews | [a](a-signed.json) | [b](b-signed.json) |
| Observed final executions | [a](a-calls.json) | [b](b-calls.json) |

## Four approvals in a rotation

The table uses the independent mode with a full reservation. The first
five checks repeat work locally to confirm each signer in turn. The node
charges for the submitted transaction including the wallet.

| Execution | First trial, cycles | Repeat, cycles |
| --- | ---: | ---: |
| Probe incumbent ECDSA | 213,693 | 213,795 |
| Probe incumbent BIP340 | 4,263,513 | 4,276,225 |
| Probe new ECDSA | 7,685,457 | 7,698,131 |
| Probe new BIP340 | 11,735,440 | 11,751,855 |
| Type before wallet signing | 14,995,761 | 15,012,139 |
| Five local checks combined | 38,893,864 | 38,952,145 |
| Local Type review after wallet signing | 14,995,761 | 15,012,139 |
| Submitted transaction | 16,725,975 | 16,741,958 |

Both trials kept the same 23,600-byte Type ELF and verifier hashes as
the previous experiment. The trials use fresh keys and signatures.
Differences in committed cycles do not measure an SDK optimization.

## Reproduce

Use Rust 1.97.1 with the riscv64imac-unknown-none-elf target, Node 22.18
or later and Git histories containing the [base](base.rev),
[observer](driver.rev), [compiler](compiler.rev) and [SDK](../signing-stages/sdk.rev)
revisions. From the repository root run

```sh
research/checked-dispatch/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

This verifies [eight digests](receipts.sha256), builds the two programs,
checks both generated SDKs and compares each reproduced file byte for
byte. No running node is needed. For new keys and two isolated chains,
prepare the [pinned node](../../node/ckb.rev) and its checkout at
`.deps/ckb`. Set `CKB_BIN` to the executable and append `--fresh`.
The script prints a new directory under `CPC_CACHE` or the default
`target/checked-dispatch`. Fresh results stay separate from the fixtures.
