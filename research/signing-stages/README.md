# A three-party signing session

This [#145](https://github.com/CellScript-Labs/CellScript/issues/145) experiment issues a new receipt on a local CKB chain. Two ordinary secp256k1 Lock groups co-sign its issuance. A separate approver signs the packed raw transaction. The holder can retire it alone. The original Co-Build Lock and its OTX rules remain outside this experiment.

The [Cryptographic Policy Cell experiment](cpc/) uses the same two assurance modes with changing membership and algorithm policy. Its approvals precede the wallet signature.

## Who authorizes which bytes

1. The [Type](approval/src/main.cell) verifies the addressed CSARG operation, group counts and the exact extra WitnessArgs layout on issuance. The approval covers the packed raw transaction under BLAKE2b-256 personalization `cs-approval-v1`. The Type takes the authorized key hash from its own 32-byte args and delegates recoverable ECDSA verification to the [pinned Fiber auth binary](https://github.com/nervosnetwork/fiber-scripts/blob/6bfcebfb62f2eee2af2cec881eaa795595268c58/deps/auth) through SPAWN and WAIT. It checks the 20-byte owner prefix and requires zero padding. The upstream binary stays external.
2. The [application](src/bundle.rs) prepares one Recipe in compiled-source and independent modes, checks identical unsigned bytes, resolves inputs and verifies the Type deployment. The harness checks the other dependencies separately. Both builders reproduce the native entry and the approval digest. Strict ProofPlan reports zero issues and the action propagates the helper's spawn and wait effects.
3. Each writer has one 65-byte lock field. The [session](src/session.rs) infers the order from the two wallets reading the extra in slot 2. Only the approver is ready at first. Both wallets become ready together and can respond in either order. The application independently reconstructs each exact message, recovers its signer and checks the final transaction in CKB-VM. The node checks the signed bytes again before submission. Replay reconstructs each stage from saved responses.
4. On burn, only the holder signs. The Type checks the addressed operation and consumption of one receipt with no successor in its group. The transaction retains the code dependencies and needs no approval witness.

The wallet profile assumes distinct singleton input groups. Its local prefix holds the transaction hash, length framing and the zeroed first witness. Each mint wallet also covers the entire extra including the approval. The application controls the participant list and exact proposed transaction. The on-chain approval covers the raw transaction only. Session identifiers bind local preparation and have no separate on-chain replay semantics. This study supplies no general authorization policy for other transactions.

## Reproduction

Use Rust 1.97.1 and Node 22.18 or newer. Run from the repository root.

```sh
./research/signing-stages/replay.sh
CKB_BIN=/absolute/path/to/ckb ./research/signing-stages/replay.sh --fresh
```

The first command fetches pinned sources, restores deployment bytes by hash and verifies the signed archives [A](a.json) and [B](b.json) without contacting a node. The second requires the [integration node revision](../../node/ckb.rev). It starts two disposable chains with new ephemeral keys and writes public results under `target/stages/fresh-{a,b}.json`. No signing keys are saved. The committed status comes from the live experiment. Offline execution verifies the transactions and group costs against those records.

| Deployment | Mint cycles | Mint Type including auth | Burn cycles | Burn Type |
| --- | ---: | ---: | ---: | ---: |
| A | 4,883,223 | 1,430,034 | 1,738,154 | 8,919 |
| B | 4,825,502 | 1,437,772 | 1,707,049 | 8,919 |

Both deployments used a 16,104-byte Type ELF and the same 150,904-byte auth program. The Type executed 21,262 instructions during mint and 1,015 during burn. Its observed stack was 15,312 and 7,120 bytes respectively. The child used 9,712 bytes. [Individual group replays](src/groups.rs) check that group cycles sum to node totals and identify each executable by SHA-256. Stack measures the decrease from each image's entry SP. Touched guest pages and child costs are recorded separately. Different keys, signatures and deployment references make these independent trials unsuitable as a compiler speed comparison.

Each deployment also checks six node refusals. Empty owner and peer seals return −11, and each stale wallet signature returns −31 with the other wallet and approver still valid. Both wallets then sign a transaction carrying an approval from the wrong key. The output Type rejects it with 1. An empty holder seal on burn returns −11. The coordinator separately rejects conflicting writes, cyclic dependencies, premature completion, invalid or duplicate replies and reuse across assurance modes.

The code is MIT-licensed under the [project license](../../LICENSE). Original projects retain their own terms. Use disposable local assets only.
