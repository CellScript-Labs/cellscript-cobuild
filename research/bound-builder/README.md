# Binding a signing operation to the deployed Type

At [7a95f19b0](compiler.rev) a Cryptographic Policy Cell transition needs
the exact generated builder admitted for the current unsigned transaction.
The [driver changes](binding.patch) extend the [argument tests](../typed-arguments/).
The Developer path supplies its local frozen-source admission hash.
The Architect path supplies its local independent admission hash. The
adapter verifies the manifest against the selected artifact, interface
and typed semantics before exposing the hash site. The application checks
its single deployed Type, key identities and proof rules separately.

Each preparation must reject the other mode's manifest, another artifact
name, a changed prefix constraint and the other mode's checked sites.
The partial rotation must reject sites from a full-width preparation.
Only after rechecking the smaller preparation can the three unchanged
approvals carry forward. Final transaction bytes must match a new signing
session with full reservations.

| Step | [First run](e.json) cycles | [Second run](f.json) cycles |
| --- | ---: | ---: |
| Initialize | 3,168,180 | 3,122,229 |
| Migrate | 4,524,631 | 4,521,835 |
| Hybrid | 4,561,174 | 4,583,511 |
| Rotate | 7,341,852 | 7,391,457 |
| Exercise successor | 4,545,312 | 4,636,269 |

Both isolated CKB 0.207.0 runs committed all five transitions. The VM
and node rejected sixteen controls per run. The host checks above are
additional. The parent retained the same ELF digest and 24,072-byte
size, 17,520-byte peak stack and 45,056 touched bytes. Total cycles
include the ordinary Lock and external ECDSA or BIP340 verification.
The sample covers one policy Cell at a time.

## Reproduce

Use the [session prerequisites](../session-v3/) and a full checkout
with the history at the [driver revision](driver.rev). The first command
checks four complete receipts, including the two [paired span controls](../paired-spans/cpc/).
The second creates two fresh local deployments with new keys. Results
stay in the compiler revision directory under `target/bound-builder`
or `CPC_CACHE`.

```sh
research/bound-builder/replay.sh
CKB_BIN=/path/to/pinned/ckb research/bound-builder/replay.sh --fresh
```
