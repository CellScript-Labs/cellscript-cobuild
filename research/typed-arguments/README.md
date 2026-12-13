# Typed signing arguments for a Cryptographic Policy Cell

[Compiler 3dc1e234e](compiler.rev) reconstructs constraints on a packed hash
operation. A concrete counterexample is the literal `cs-cpc-auth-v1` with
one extra zero. BLAKE2b pads the parameter in both cases. A wallet that
compares only digests misses this change. The Rust harness recomputes the
descriptor after the edit, checks digest equality and requires a refusal
against the program's hash site. It checks the Type Script identity and
compares the digest with a separate implementation before dispatch.

The [patch](site.patch) also checks both generated SDKs. Each of the five
transitions rejects changes to the exact domain or its length, prefix
width, empty suffix, span count, position, length and packed end pointer.
A different 32-byte prefix is still well typed. The application checks
its value separately. The ordinary Lock covers the final policy proofs
with its own length framing.

## Isolated CKB 0.207.0 evidence

| Transition | [First run](e.json) cycles | [Second run](f.json) cycles |
| --- | ---: | ---: |
| Initialize | 3,152,159 | 3,152,772 |
| Migrate | 4,569,385 | 4,594,758 |
| Hybrid | 4,558,751 | 4,517,387 |
| Rotate | 7,339,836 | 7,376,981 |
| Exercise successor | 4,588,655 | 4,584,274 |

Each run committed five transitions and recorded sixteen refusals.
The costs include the wallet and external verification. Both used the
same 24,072-byte policy ELF as the [earlier study](../dual-sdk/).
Peak parent stack was 17,520 bytes, with 45,056 guest bytes touched.
The policy uses one Cell, recoverable ECDSA and BIP340. Its application
selects the site and enforces signer authority.

## Reproduction

Use the [pinned SDK, Fiber and node prerequisites](../session-v3/).
The [driver](driver.rev) supplies the exact session implementation and
baseline revisions. The default command reproduces two older deployments
and the two runs above. It compares all four complete receipts byte for
byte and exercises both assurance modes on each transaction.

```sh
research/typed-arguments/replay.sh
CKB_BIN=/path/to/pinned/ckb research/typed-arguments/replay.sh --fresh
```

The fresh command uses new local test keys and isolated chains. It leaves
the receipts under the compiler revision in `target/typed-arguments`
or `CPC_CACHE`. Transaction identities and cycles vary with fresh keys.
