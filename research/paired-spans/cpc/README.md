# CPC with paired ranges on the 0.40 compiler

The [first](e.json) and [second](f.json) deployments use the same
[migrated source](../../authoring-v16/source/research/signing-stages/cpc)
and [compiler](compiler.rev). Each has a distinct policy and six fresh
participant identities. CKB 0.207.0 at the [node pin](../../../node/ckb.rev)
committed all ten transactions. The two SDK modes agree on the final
transactions. Compact and full placeholder plans reach identical bytes.
The partial rotation may resize only the last reservation. The wallet
approves after the other signers.

| Step | First transaction cycles | Second transaction cycles |
| --- | ---: | ---: |
| Initialize | 3,197,789 | 3,151,900 |
| Migrate | 4,569,704 | 4,579,974 |
| Hybrid | 4,538,421 | 4,540,944 |
| Rotate | 7,344,886 | 7,351,759 |
| Exercise | 4,572,915 | 4,580,850 |

The CPC parent is 24,072 bytes. Its peak guest stack is 17,520 bytes in
each step. The receipts split parent, wallet, verifier and loading work.
Fresh keys, proofs and transaction hashes vary, so these totals cannot
isolate a compiler optimization. See the [matched study](../README.md)
for fixed input comparisons. Each of the 16 control names, first failing
Script positions and exits agrees with the [previous two deployments](../../authoring-v16/signed).
The new data hash is
`0x06c7a6172a05dd362a9d1a1a0372982e8a53fe13d42a0445e996526f6f346098`.
A different deployed program changes its identity even at identical size.

## Reproduce

Use a full clone and the [CPC prerequisites](../../signing-stages/cpc).
From the repository root run the following offline transaction replay.
It checks receipt hashes and reconstructs both files. Building the tools
may download pinned dependencies.

```sh
research/paired-spans/cpc/replay.sh
```

The script extracts the [driver](driver.rev) and takes the migrated
source from the [parent study pin](../driver.rev). For fresh signatures
prepare the checkout with `./scripts/prepare.sh --node`, build the pinned
CKB integration binary and set `CKB_BIN` to its absolute path. Append
`--fresh` to the command. The resulting `fresh-e.json` and `fresh-f.json`
live under `target/paired-spans-cpc/<compiler-revision>` unless
`CPC_CACHE` selects another directory. Each uses local test keys.
This ECDSA and Schnorr profile retains its external verifier. It does
not certify other signing or rotation policies.
