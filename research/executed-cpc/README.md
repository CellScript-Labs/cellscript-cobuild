# Check the CPC message at each verifier invocation

[4b653752c](compiler.rev) used two new sets of six local owners on two
fresh CKB 0.207.0 development chains. Each committed deployment and five
signed transitions. Both generated SDKs checked the same signed bytes.
Each chain refused 22 controls. The [fixtures](fixtures.rev) supply the
[policy, verifier and prior budget](../framed-cpc/) and the
[typed site checks](../typed-cpc/). The policy retains its 23,600 byte
ELF and the k256 child retains its 100,896 byte ELF. No new deployment
identity is inferred from unchanged code. The policy Type arguments
include the actual deployment transaction hash.

| Transition | [First cycles](a.json) | [Repeat cycles](b.json) | Verifier proof sizes in order |
| --- | ---: | ---: | --- |
| Initialize | 5,687,258 | 5,693,622 | 103 |
| Migrate | 9,246,238 | 9,277,246 | 103, 96 |
| Hybrid | 9,227,835 | 9,254,058 | 96, 103 |
| Rotate | 16,750,455 | 16,751,016 | 103, 96, 104, 96 |
| Exercise | 9,230,289 | 9,254,801 | 104, 96 |

These totals include wallet verification. The rotation Type groups cost
15,008,758 and 15,024,304 cycles. Each parent used 17,760 bytes of
observed stack and touched 45,056 bytes in guest pages. Each child
touched 126,976 bytes, with at most 15,664 observed stack bytes. The
ordinary measurement is separate from the [observer](watch.rs). Each
receipt retains per-image instructions, synchronous syscall cost and
group scheduler and loading cost. The original ceilings apply.

## What the VM actually passed to the verifier

The [first](a-calls.json) and [repeat](b-calls.json) diagnostic replays
observe the unique call from the admitted policy digest helper. The
observer reads the actual domain, prefix, suffix, transaction range and
returned bytes. It also observes the four hex arguments consumed while
loading each child. Proof bytes are matched to the next witness field
and recorded by length and hash. For accepted transactions each
selector, owner, verifier and digest must agree with both SDK reviews.
The independent preimage is the Type Script hash and the complete raw
transaction under the 14-byte domain `cs-cpc-auth-v1`.

A rotation computes the message once and passes it to four children.
The two ECDSA proofs contain a 33-byte key and a 70 or 71 byte DER
signature. The two BIP340 proofs have fixed width. No role can reuse a
different role's authorization just because the digest matches.

| Outcome per chain | Transactions | Completed policy hashes | Children loaded |
| --- | ---: | ---: | ---: |
| Accepted | 5 | 5 | 11 |
| Version or algorithm, exit 43 | 2 | 0 | 0 |
| Revision, exit 44 | 2 | 2 | 0 |
| Downgrade, exit 45 | 1 | 1 | 0 |
| Layout, exit 47 | 6 | 6 | 0 |
| Signature, exit 48 | 10 | 10 | 17 |

The stale ordinary wallet fails at its Lock with −31. It is excluded
from Type replay. When the first through fourth rotation approvals
are invalid, the observed child counts are one through four respectively.
These results cover this deployment, policy, verifier and transaction
family. They provide retrospective evidence only. They do not prove a
general interpreter for signing branches or certify external cryptography.

## Reproduction

Use Rust 1.97.1 with riscv64imac-unknown-none-elf, Node 22.18 or later
and full Git checkouts containing the [compiler](compiler.rev) and
[SDK](../signing-stages/sdk.rev) commits. Run from this repository.

```sh
research/executed-cpc/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The driver extracts source into a disposable directory, checks the
[record digests](receipts.sha256), recompiles both programs, verifies
the original receipts, and compares the [observed calls](check.mjs).
For fresh local trials, prepare the [node](../../node/), set CKB_BIN
to the pinned executable and append `--fresh`. New evidence goes to
a separate directory. CPC_CACHE selects the build cache and output root.
