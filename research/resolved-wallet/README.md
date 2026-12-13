# CPC wallet approval in signing session v5

The [wallet change](wallet.patch) runs the CPC Type approvals and the
secp256k1 wallet through one session. The wallet now identifies its input
by the hash of the complete Lock and supplies the actual previous output,
data and OutPoint. Its message includes the transaction hash, the first
witness with 65 zero bytes in its lock, and the extra witness carrying
the completed Type approvals. Changing that extra witness invalidates the
wallet message. A different observed input fails before dispatch.

The generated TypeScript SDKs check the same ordered coverage, descriptor
and digest as the Rust session for each signed transaction. The
[proof-dependent caller checks](../branch-review/) still run on the
concrete Type probes. A signature over a correct digest alone cannot prove
which caller executed.

## Results

Two fresh, isolated CKB 0.207.0 deployments each completed initialization,
migration, hybrid use, rotation and exercise. The node refused 22 controls
per deployment. Across both trials, the host observed 152 dispatch probes
and 44 signed candidates in the two assurance modes. All 152 incorrect
caller selections failed. The local replay reproduced all twelve files
byte for byte.

| Evidence | A | B |
| --- | --- | --- |
| Committed transactions and controls | [A](a.json) | [B](b.json) |
| Requests before signing | [A](a-preflight.json) | [B](b-preflight.json) |
| Type calls | [A](a-calls.json) | [B](b-calls.json) |
| Signed candidates | [A](a-signed.json) | [B](b-signed.json) |
| Executed callers | [A](a-execution.json) | [B](b-execution.json) |
| Wallet inputs and approval scopes | [A](a-wallet.json) | [B](b-wallet.json) |
| Rotation cycles, whole transaction | 16,704,438 | 16,743,010 |
| Rotation cycles, Type group | 14,995,266 | 15,007,904 |
| Rotation cycles, Lock group | 1,709,172 | 1,735,106 |

The guest comparison produced identical bytes for each fixed source under
both compiler revisions and both assurance modes. The control ELF is
23,600 bytes and the branched ELF is 24,424 bytes. Keys and OutPoints
vary by trial, so these measurements cannot establish a speedup. This
research deployment still needs trusted live observations, an authorized
policy, authentic verifier dependencies and complete transaction validation.

## Reproduce

Use Rust 1.97.1 with riscv64imac-unknown-none-elf, Node 22.18 or newer,
and full Git histories for this repository, [CellScript](compiler.rev)
and the [CKB SDK](../signing-stages/sdk.rev). The [driver](replay.sh)
uses the [pinned study](harness.rev) and checks the [receipt hashes](receipts.sha256).

```sh
research/resolved-wallet/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
research/resolved-wallet/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --guests
```

For new deployments prepare the [pinned CKB checkout](../../node/ckb.rev)
under `.deps/ckb`, set `CKB_BIN` to the matching executable and append
`--fresh` to the first command. New evidence goes to a unique directory
under `CPC_CACHE` or `target/resolved-wallet`.
