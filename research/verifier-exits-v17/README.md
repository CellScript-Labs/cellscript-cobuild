# CPC verifier process review on 0.40

**Pending execution.** This directory contains the replay driver and
acceptance criteria for [CellScript 30700a57](https://github.com/CellScript-Labs/CellScript/commit/30700a578d09c31854c42b02ff7005ad75a3be10).
The [previous receipts](../ordered-reads-v17/) cover transaction reads
and dispatch. They predate the verifier exit checks.

## What the replay measures

The CPC Type computes one digest for all policy members. The
[observer](events.rs) passes the parent steps, raw program bytes, arguments,
process identity and normal child exits from one VM run to the SDK.
The driver also records the digest, arguments and exit codes independently.
A yielded VM supplies no exit. Loader and scheduler failures must fail
the replay.

The [comparison](check.mjs) expects 76 preflight reviews and 22 signed
reviews on each of two local deployments. Both SDK modes cover compact
and full reservations, partial rotation and extension. Every earlier
approval must match the committed proof and exit with zero. A pending
approval must reach the selected member with the framed control removed
from its payload. The verifier must exit with 1 and the Type with 48.
Wallet and signed reviews require all children to succeed. An early
layout rejection should create no child.

Before each first approval the driver repeats the probe, changing only
the exit event delivered to the SDK. The SDK must reject all 22 altered
observations per deployment while the original Type report stays equal.
The [driver patch](driver.patch) uses the compiler's VM observers directly.
The [dispatch patch](observer.patch) records accepted observations in
the same order as the signing reviews. The historical compiler, guest
and receipts remain pinned in their original directories.

## Run

Use the [wallet prerequisites](../wallet-v17/README.md#reproduction),
including the pinned node executable in `CKB_BIN`. The compiler checkout
must contain [the recorded revision](compiler.rev). Run from a complete
Git clone containing [the driver revision](driver.rev).

```sh
./research/verifier-exits-v17/replay.sh ../CellScript ../ckb-sdk-rust --fresh
```

After successful completion keep the directory printed as `New evidence in`.
To replay the same signed transactions, pass its path as the third argument
in place of `--fresh`. The repeat compares the two event files byte for
byte alongside the existing receipt checks. Both runs also compare guest
images, stack usage, syscall counts, refusal locations and signing paths
against the previous wallet study. These checks apply to the pinned
hex4 verifier and CPC Type only.
