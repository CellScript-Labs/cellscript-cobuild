# Cryptographic Policy Cell with session v4

The [pinned compiler](../compiler.rev) requires an explicit frame for
every packed, witness and seal read. A member signs the ordinary raw
transaction range without a length prefix. Its prefix is the policy
Type hash. The wallet covers the final extra with a u64 length.
The [previous builder experiment](../../bound-builder/) establishes
the preparation and deployment checks. This replay tests them under
the new session identity. Historical signed transactions remain
separate controls. No prior signing session is imported.

| Operation | [Run E](e.json) cycles | [Run F](f.json) cycles |
| --- | ---: | ---: |
| Initialize | 3,127,669 | 3,179,673 |
| Migrate | 4,552,609 | 4,498,521 |
| Hybrid | 4,569,669 | 4,541,082 |
| Rotate | 7,303,657 | 7,398,030 |
| Exercise successor | 4,564,019 | 4,607,234 |

Two isolated CKB 0.207.0 deployments committed ten transitions and
rejected 32 controls. Every step checked both SDK modes, one-byte and
full-width reservations, local group execution and the signed node
result. Partial rotation retained three eligible member approvals
and obtained the fourth. The final bytes matched a new full-width
session. The parent ELF is 24,072 bytes with a measured stack of
17,520 bytes and 45,056 touched guest page bytes. Total cycles include
the standard wallet and the pinned external ECDSA and BIP340 verifier.

Use the [same prerequisites](../) and run from the repository root.

```sh
research/framed-approval/cpc/replay.sh
CKB_BIN=/path/to/ckb research/framed-approval/cpc/replay.sh --fresh
```

The first command replays these two receipts and the two historical
[paired-span](../../paired-spans/cpc/) controls, checking each result
byte for byte. The second runs two fresh local deployments. Use
`CPC_CACHE` to relocate the cache. The experiment covers one policy
Cell and fixed cryptographic proof widths. It provides no evidence
for resizing an arbitrary external proof.
