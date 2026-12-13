# Check the next CPC verifier before asking for a signature

A key shared by two roles might receive the right digest for the wrong
role. The [driver](dispatch.patch) now checks which verifier the actual
Type reaches before each signer responds. Two fresh CKB 0.207.0
development chains committed two deployments and ten signed transitions
with twelve new local owners. Both SDK modes checked the same final bytes.
All 44 node controls rejected. These are separate trials from the earlier
[post-signing observations](../executed-cpc/).

## What the wallet can learn

[The preflight](preflight.rs) accepts only a request currently ready in
the admitted session. It selects a serial order among the policy writers
that are ready together. Each probe uses a private copy of the raw
transaction with prior approvals verified and preserved. Outstanding
proofs contain zeros at the maximum policy width, including a real
little-endian length prefix for DER. These copies never reach the node.

The Type runs with the real child ELF. It must reach precisely the
expected sequence of children, then reject the all-zero proof at the
requested position with exit 48. The observer checks the selected Type,
hash helper, domain, preimage ranges, digest, verifier code, algorithm,
key and proof bytes. A different key, algorithm, verifier, digest or
call count fails the comparison before the driver can request a seal.
The ordinary wallet is last. At that point the probe must equal the
session candidate byte for byte and the complete Type must pass.
The wallet covers the final extra witness and its actual length.

The [first](a-preflight.json) and [second](b-preflight.json) records
each contain 54 policy probes and 22 wallet checks. These counts include
both SDK modes, one-byte and full reservations, a restored partial
rotation and its extension. Only the first three approvals carry over
to the extended rotation. The fourth request is reissued before asking
the wallet. The [comparison](check.mjs) requires the same observations
in both modes and the same signer order as final execution.

## Cost of checking one rotation

| Operation | [First trial](a.json) cycles | [Repeat](b.json) cycles |
| --- | ---: | ---: |
| Probe incumbent ECDSA | 213,695 | 213,729 |
| Probe incumbent BIP340 | 4,271,432 | 4,275,672 |
| Probe new ECDSA | 7,693,259 | 7,697,765 |
| Probe new BIP340 | 11,744,189 | 11,759,739 |
| Check the Type before wallet signing | 15,004,422 | 15,020,064 |
| Total simulated Type cycles for these five local checks | 38,926,997 | 38,966,969 |
| Committed transaction including the wallet | 16,700,262 | 16,773,802 |

The first five rows use the full reservation and independent mode. The
driver repeats earlier verifications to reach the next signer. This
cost belongs to local review. The deployed Type and verifier keep their
previous ELF identities and use no new instructions for the probes.
The [final calls](a-calls.json) and [repeat](b-calls.json) include four
ordered proofs of 103, 96, 104 and 96 bytes at rotation. Final admission
still requires real signatures, the actual Script groups and the exact
transaction. The probe does not prove a future branch for an arbitrary
protocol whose decisions depend on the seal itself.

## Reproduce

Use Rust 1.97.1 with riscv64imac-unknown-none-elf, Node 22.18 or later,
and full Git checkouts containing the [compiler](compiler.rev),
[driver](driver.rev) and [SDK](../signing-stages/sdk.rev) commits.

```sh
research/preflight-cpc/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

Replay verifies the six [receipt digests](receipts.sha256), rebuilds the
two programs and both SDKs and reproduces the saved evidence. For fresh
trials prepare the [pinned development node](../../node/), set CKB_BIN
to its executable and append `--fresh`. CPC_CACHE selects the build
cache and the separate location for new receipts.
