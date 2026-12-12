# Maintaining Transaction Co-Build

1. Start from a clean clone. Run `./scripts/check.sh` at the repository root and retain the selected commit, Rust and LLVM versions, and test output. The compiler is fetched at [compiler.rev](../compiler.rev). The reference protocol is recorded in [upstream.rev](../upstream.rev).
2. For a change in reference behavior, inspect [the original entry](https://github.com/cryptape/ckb-transaction-cobuild-poc/blob/e29514f9b1206b40f2bbc7b97e86c6f35373b0b0/contracts/transaction-cobuild-type-demo/src/entry.rs), its callers, serialization and linked dependencies. Record the new provenance separately. Keep the old commit and fixtures reachable. Rebuild the original and reproduce prior verdicts before attributing a delta to the compiler.
3. Review the generated metadata, EffectFacts, proof obligations, ELF hash and deployment identities. Put protocol improvements on a distinct change path with their own acceptance cases. Never silently regenerate expected results to pass CI.
4. Before any migration, check the exact deployed Lock and Type identities, data encoding, argument lengths, witness fields, code dependencies and live Cell selection. Require both Developer and Architect acceptance and signed transactions on a pinned local CKB node. Neither mainnet deployment nor replacement is authorized here.
5. Keep [feedback](../CELLSCRIPT_FEEDBACK.md), [evidence](EQUIVALENCE.md), original notices, author history and unresolved items with the repository. Any access grant, transfer or change in long-term ownership requires authorization from both parties.

## Composition to validate

A message may contain multiple actions. Bind each to its actual group and reserve witness offsets before signing. A successful individual action cannot establish completeness of the message.

Run [the node replay](SIGNED_NODE.md) for the two-party case. It verifies both Type groups on one transaction, using host construction and the two original Rust Locks. Repeat all saved controls and the upstream suite before changing a compiler or protocol pin. Test the three hash domains separately. Reject witness schema mismatches before requesting a signature.

Future ProtocolBundle and Recipe checks must bind the actual Lock and Type programs, genesis secp data, signer order, message carrier, additional witness, input data and OTX ranges. The current signed run does not certify that composition.

The [joint Spore study](JOINT.md) extends the host construction to two message revisions. Run `./scripts/joint.sh --saved` for both archived deployments, or `./scripts/joint.sh --live` to add a fresh signed chain. Review [spore.rev](../spore.rev) alongside the original pins. Never replace a complete raw slot with an encoded table to satisfy the current SDK.
