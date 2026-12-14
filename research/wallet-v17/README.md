# CPC wallet replay on CellScript 0.40

Two new local chains used the [same unanimous policy](../branch-review/policy/)
and the [wallet signing driver](../wallet-signing/) at
[f05da4ed](https://github.com/CellScript-Labs/cellscript-cobuild/tree/f05da4edf804043b8933e25e6003d0f89897dc82).
The driver built the policy and SDKs from
[cb1f9595](https://github.com/CellScript-Labs/CellScript/commit/cb1f9595111c7a1c424dcd61e79f18c9127dc2c7)
and used the [pinned node](../../node/ckb.rev). Each chain committed five
transitions. Each rejected 21 invalid Type transitions and one stale wallet
signature. [The comparison](compare.mjs) checks each error code, position
and program against the earlier run, accounting for the new policy hash.

| Transition | [A](a.json) cycles | [B](b.json) cycles |
| --- | ---: | ---: |
| Initialize | 5,672,709 | 5,665,411 |
| Migrate | 9,256,137 | 9,257,909 |
| Hybrid | 9,261,664 | 9,255,957 |
| Rotate | 16,719,158 | 16,765,664 |
| Exercise | 9,266,712 | 9,269,823 |

## What each wallet checked

The two deployments supplied 152 [pre-dispatch](a-preflight.json)
[requests](b-preflight.json) and 44 [signed](a-signed.json)
[reconstructions](b-signed.json). The observer checked 196 calls. A wrong
caller failed even when its digest matched. The signed controls required
the execution trace. Both modes checked the partial signing state and
reassembled identical transaction bytes for the corresponding proposal.

During rotation the fourth reservation grew from one byte to 96 bytes.
Both [A](a-resize.json) and [B](b-resize.json) retained three eligible
approvals. The fourth member received a new request before the wallet
signed. [Stage records A](a-stages.json) and [B](b-stages.json) include
the pending writers, request identities and final packed transactions.

The [host verifier](../wallet-signing/review-proofs.mjs) checked 12 DER
proofs, ten BIP340 proofs and ten standard wallet signatures. It rejected
a changed identity, a changed digest and a truncated proof for each
response. These 96 host checks are separate from the 44 node rejections.

## Guest identity and measured costs

The [guest check](check-guests.sh) compiles the policy at
[106d7db0](https://github.com/CellScript-Labs/CellScript/commit/106d7db048a29f4fc21eb4892d10a48f91855975)
and cb1f9595 in both assurance modes. All four artifacts match byte for
byte. The isolated driver checks [the ELF digest](profiles.patch) and
[the deployed code hash](deployment.patch) independently. The historical
control digest, verifier, wallet and genesis stay fixed. The archived
driver and its original evidence remain reproducible on their own pins.

Compared with the previous [A](../wallet-signing/a.json) and
[B](../wallet-signing/b.json), each parent executed two fewer Cell field
reads and one additional Witness read. The other syscall counts were
unchanged. Parent instructions summed across the five transitions moved
from 210,843 to 208,199 on A and from 210,890 to 208,194 on B. The parent
ELF grew from 24,424 to 24,448 bytes. Peak parent stack remained 17,872
bytes. The table includes child and wallet execution. Fresh OutPoints and
proofs differ across deployments, so total cycle changes cannot be
attributed to compiler changes alone.

## Reproduction

Use a full Git clone, Node 22.23.2, Rust 1.97.1 with the
`riscv64imac-unknown-none-elf` target, both pinned compiler commits and
the [CKB Rust SDK revision](../signing-stages/sdk.rev).

```sh
./research/wallet-v17/check-guests.sh ../CellScript ../ckb-sdk-rust
./research/wallet-v17/replay.sh ../CellScript ../ckb-sdk-rust
```

To run two new local chains, check out the pinned node at `.deps/ckb`,
set `CKB_BIN` to the integration binary and append `--fresh` to the replay
command. The driver writes public receipts under `CPC_CACHE` and discards
temporary signing state. The results cover this single policy and
standard wallet. They confer no deployment or production approval.
