# Appending an order under the 0.40 signing rules

The [local deployment](signed.json) ran both the upstream and translated
message-first Type. It used the [v17 source](../checked-v17/translation.rev)
and [CellScript 0.40](https://github.com/CellScript-Labs/CellScript/commit/8ce2dff0e2da4d9f5efaff40c365bbdfd9a1e5f6).
The original Co-Build Locks and auth program execute the settlement.
The Type runs earlier in the lifecycle. These results concern the
[three explicit message profiles](coverage.jsonl) on this CKB 0.207.0 chain.

| Personalization | Operation | Signer records per arm |
| --- | --- | ---: |
| `ckb-tcob-sighash` | Mint, rotate, burn | 5 |
| `ckb-tcob-sgohash` | Fund two order ranges | 2 |
| `ckb-tcob-otxhash` | Prefix, retained order, second order | 3 |

Adding the second input moves slot 1 from the extras into the input
witnesses. The same 181 bytes remain at the same absolute position.
The [application](../segment-approval/approval.rs) verifies the first
signature again against the payment, the proposed transaction and the
two actual input ranges. A changed descriptor requires review. Here
the first owner's digest stays fixed and the protocol permits retention.

Both [generated wallet checks](../segment-approval/append.mjs) run
before the second order is signed and after the proof is inserted.
[Dispatch records](dispatch.jsonl) bind the proposed and signed bytes.
The [comparison](check.mjs) checks domains and connects the two final
wallet reviews per arm to independent replay of the actual Script groups.

| Arm | Prefix dry run, cycles | Settlement, cycles | Confirmed spends | Refusals |
| --- | ---: | ---: | ---: | ---: |
| Original | 3,126,169 | 6,282,853 | 5 | 11 |
| Translated | 3,111,554 | 6,288,159 | 5 | 11 |

Each prefix was dry-run before settlement consumed the funding Cells.
The figures exclude deployment. They are observations on different
signed transactions and make no claim about relative compiler cost.
The [shared-input case](../mixed-signing-v17/) separately checks a
standard wallet and a raw Lock sharing a native Type group.

## Reproduce

Use the [reference build prerequisites](../../docs/SIGNED_NODE.md#reproduce),
a full checkout and Node 22.18 or newer. Build `cellc` at [compiler.rev](compiler.rev)
and provide its absolute path. Run from the repository root.

```sh
./scripts/prepare.sh --node
./scripts/reference.sh
export CELLC=/path/to/CellScript/target/debug/cellc
research/segment-approval-v17/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
CKB_BIN=/path/to/ckb research/segment-approval-v17/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --fresh
```

[Replay](replay.sh) unpacks the [pinned experiment](driver.rev) and
selects the complete v17 source tree separately. It requires equal
compiled and independently admitted message Type ELFs and the original
v17 hash. Offline verification checks [the archived hashes](receipts.sha256),
replays the transactions and reproduces the wallet callbacks.
Fresh execution uses disposable keys and the [pinned integration node](../../node/ckb.rev).
It writes a separate set of receipts. Neither path grants general approval
to reuse signatures across unrelated protocols.
