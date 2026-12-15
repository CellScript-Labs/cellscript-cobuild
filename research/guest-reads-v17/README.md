# Ordered Co-Build reads on 0.40

The [pinned replay](https://github.com/CellScript-Labs/cellscript-cobuild/tree/a65797a4b3604c6b00b15c04c8ba741000545aad/research/segment-approval-v17)
ran with [CellScript 88c25a0f](https://github.com/CellScript-Labs/CellScript/commit/88c25a0f9511b1ae1329a76b8d86f34b1320374c).
It covered the archived deployment and a [separate integration chain](receipts/signed.json).
Each deployment ran both the original and the translated message Type.
The original Lock programs and dynamically loaded auth library verified the signatures
in both arms. The application checks the first signature again before adding an order.
Both generated SDKs review that extension.

## Results

The [table inputs](receipts/summary.json) count one deployment, combining both arms.
The archive produced the same counts. A group is one execution of one Lock
on one candidate. These include dry runs and individual Lock replays of rejected
transactions. The observer runs each group again without instrumentation.

| Message domain | Groups | Lock exit 5 | Guest calls | Message updates | Altered traces refused |
| --- | ---: | ---: | ---: | ---: | ---: |
| `ckb-tcob-sighash` | 48 | 8 | 1,556 | 392 | 576 |
| `ckb-tcob-sgohash` | 8 | 2 | 240 | 48 | 96 |
| `ckb-tcob-otxhash` | 14 | 4 | 338 | 164 | 168 |
| Total | 70 | 14 | 2,134 | 604 | 840 |

Each arm confirmed mint, rotation, burn, funding and settlement. The prefix
was dry-run before settlement. Two re-signed mint controls also passed per
arm. In 14 of 22 transaction refusals a Lock refused its signature.
The other eight failed in the Type after their Locks accepted. The
[individual controls](control.rs) exercise even the peers that an earlier
failure can leave unexecuted during whole-transaction verification.

| New deployment | Five confirmed spends, cycles | Prefix dry run, cycles |
| --- | ---: | ---: |
| Original Type | 28,075,575 | 3,095,604 |
| Translated Type | 28,018,024 | 3,128,016 |

Different signatures and deployment identities affect these observations.
The figures exclude deployment. They cannot isolate compiler overhead.

## What the observer checks

* The [observer](guest.rs) delegates every syscall to the pinned CKB
  implementation. It compares the exit and cycles with the uninstrumented
  Script group. The existing driver checks aggregate execution against the node.
* The [read checks](delivery.rs) bind the group and absolute coordinates,
  offsets, status, lengths and actual guest memory to the packed candidate
  and resolved Cells. They include short buffers, enumeration termination,
  the exact auth code mapping and the curve table. A 281-byte rotation
  witness arrives in two pieces of 256 and 25 bytes.
* The [message reconstruction](rebuild.rs) checks each update's source,
  framing, size and payload commitment against the independent checker.
  It hashes the delivered bytes in protocol order and checks the recovered
  signer against the owner's Lock arguments. A scan can visit a Cell whose
  bytes the current signature excludes. The second order visits the first
  input while selecting its own amount. If the first signature fails, the
  first Lock stops its scan immediately after auth returns.
* The [cross-check](audit.mjs) joins the 20 principal cases to the
  [signer reviews](receipts/coverage.jsonl) by full packed identity, raw
  hash, group, domain, descriptor and digest. Adding an order changes
  the packed transaction and the first descriptor. That order's digest
  and ordered updates stay fixed. Changing either order output invalidates
  only its own signature.

The [read records](receipts/reads.jsonl) use SHA-256 for delivered byte
ranges and hexadecimal source selectors. For syscall 2091, `requested`
records mapping size and `extent` is the selected content length. For a
normal load they are the guest length word before and after the call.
A failed enumeration copies no bytes. Each trace has twelve refusal
controls covering coordinates, byte contents, length, status, order,
missing calls and the mapped verifier code. This checks delivery and
independent reconstruction. Internal writes to the guest hash state
are outside the observation.

## Reproduce

Use complete Git checkouts, Rust 1.97.1 and Node 22.18 or newer.
Follow the [reference build instructions](../../docs/SIGNED_NODE.md#reproduce)
and use the [recorded compiler](compiler.rev) and
[CKB SDK](../mixed-bundle/sdk.rev). From the repository root run

```sh
./scripts/prepare.sh --node
./scripts/reference.sh
./research/guest-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust
./research/guest-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust --archive
CKB_BIN=/path/to/ckb ./research/guest-reads-v17/replay.sh ../CellScript ../ckb-sdk-rust --fresh
```

Default replay checks the [saved transactions](receipts/receipts.sha256)
and reproduces both [observations](receipts/observations.sha256) byte
for byte. The archive option checks the [earlier observations](archive.sha256).
Only `--fresh` starts a disposable chain and produces new signatures.
It prints the directory of the new receipts. All three runs use the
[existing driver](driver.rev) with an isolated [overlay](driver.patch).
