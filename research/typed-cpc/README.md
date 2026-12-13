# CPC signing with a checked operation kind

At [e4e1b0984](compiler.rev) the generated builder distinguishes a packed
gather from a raw transaction hash with empty CellDeps. The [driver
change](sites.patch) requires one packed operation owned by
`helper:policy_digest`. It verifies the site before signing and again on
the signed transaction. Both roles reject removing the kind, replacing
the operation with a well-formed raw projection at the same instruction,
altering the prefix constraint, swapping assurance modes or selecting
another artifact. The TypeScript test also rejects using the raw API on
this operation.

The [pinned study](fixtures.rev) supplies the [policy](../framed-cpc/policy/),
[verifier](../framed-cpc/verifier/), [cost ceilings](../framed-cpc/budgets.json)
and [checks](../framed-cpc/check.mjs). There is no new verifier interface.
The policy signs the Type hash followed by the complete raw transaction
under `cs-cpc-auth-v1`. The standard secp wallet signs the final extra.
The independent checker binds the parent and invocation contract.
External k256 verification runs on the node and under the VM replay.

## Fresh executions

Each CKB 0.207.0 development chain committed deployment and all five
transitions. Both assurance modes use the same signed transaction.
The host replay also tested the variable proof reservations, partial
approval, reissue, reordered responses and wallet dependency from the
[framed study](../framed-cpc/). Each chain refused 22 controls, including
a second incorrect length, truncated DER, omitted and replayed proofs,
downgrade, stale revision and a stale final wallet. The missing and
substituted site checks are host checks outside that count.

| Step | Extra bytes | [First](a.json) cycles | [Repeat](b.json) cycles |
| --- | ---: | ---: | ---: |
| Initialize | 127 | 5,657,419 | 5,693,432 |
| Migrate | 223 | 9,262,409 | 9,268,298 |
| Hybrid | 223 | 9,263,905 | 9,256,392 |
| Rotate | 427 | 16,744,862 | 16,700,264 |
| Exercise | 224 | 9,242,614 | 9,210,334 |

The rotation totals include 15,010,782 and 14,982,297 Type cycles,
including the four children. The standard wallet used 1,734,080 and
1,717,967 cycles. This study covers one unanimous policy Cell with
two specific algorithms. It gives no authorization to migrate a live
deployment.

## Reproduce

Use a Git checkout with full history and the [framed study
prerequisites](../framed-cpc/). Run `research/typed-cpc/replay.sh` from
the repository root. It creates a temporary shared clone, replays the
pinned driver with the updated builder assertions, checks both SDKs
and compares both complete receipts. Set `CKB_BIN` to the pinned
integration executable and append `--fresh` to create new chains. The
output directory defaults to `target/typed-cpc-cache`. Set `CPC_CACHE`
to preserve a different location.
