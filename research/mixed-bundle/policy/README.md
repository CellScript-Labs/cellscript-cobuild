# Two Type groups sharing one signed CSPOL witness

A single owner retires receipt A and issues receipt B in the same transaction. A's first group input and B's first group output both resolve to physical index 0. The standard wallet signs that WitnessArgs and the separate 8,193-byte material. The owner later spends B as the only input. Both steps succeed without another participant providing an entry slot.

This is an application experiment derived from [the stream receipt](../stream/README.md). The authorization program is the standard secp256k1 Lock. The archived deployment also carries an unused auth binary from the common harness. The business transactions do not depend on it. The experiment does not ask a raw Co-Build Lock to parse WitnessArgs.

## What the encoding establishes

[One Data2 ELF](actions.cell) dispatches mint (tag 10) and burn (tag 20) under a [named Type artifact](Cell.toml). The two Scripts have distinct arguments 0x01 and 0x02. Each checks its own group cardinality, the extra witness count and length, and the BLAKE2b digest in its receipt. The two groups have independent rules. There is no cross-group requirement to mint a successor when burning, no global uniqueness rule and no asset conservation claim.

Each record carries a 12-byte CSARGv1 encoding of a u32 length. The [generated SDK driver](encode.mjs) keys records by role and full Script hash. It requires canonical order regardless of insertion order and rejects duplicate keys. The shared CSPOLv1 payload occupies 166 bytes. With two field lengths, a 16-byte table header and a 65-byte signature, the packed slot occupies 255 bytes. The large raw witness is outside this slot. The owner must have the material available to spend the receipt.

[The standard signing code](../../../node/src/placement.rs) hashes the raw transaction hash, the length-framed zeroed-seal slot and the length-framed extra in order. [Independent replay](../../../node/src/placement/stream/policy/replay.rs) reconstructs each transaction, recovers the signer with a separately computed digest, checks complete CKB-VM execution and reconciles the sum of group cycles to the local node.

| Step | Slot 0 bytes | Burn cycles | Mint cycles | First total | Repeat total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mint A | 178 | | 189,566 | 2,201,196 | 2,222,735 |
| Burn A and mint B | 255 | 190,108 | 191,136 | 2,417,041 | 2,418,412 |
| Burn B | 178 | 188,538 | | 2,228,314 | 2,196,522 |

[First receipts](policy.json) and [repeat receipts](repeat/policy.json) use fresh keys and separate local deployments. The [first](groups.json) and [repeat](repeat/groups.json) Type group records match exactly. The totals include the varying secp Lock costs. The Type ELF is 13,296 bytes. Its deployment uses 13,396 CKB with the harness allowance. Each Type execution observes 5,136 guest stack bytes and 28,672 touched guest bytes.

Each rotation has five refusal controls. Removing either group record and signing again gives exit 25 in that group. Signing the wrong length in either record gives exit 5 in that group. Flipping the last material byte after signing gives Lock exit −31. The replay checks the failing source, code hash and exit on every control.

## Keep deployment and interface identity separate from encoding

[The version control](identity.mjs) builds a second package that interprets the same u32 as the last index. With the same numeric input and Script keys, both SDKs generate identical bytes. For the same 8,193-byte material the index must instead be 8,192. The candidate is compiled and independently checked only. It has no deployment in these transactions.

[The pinned identities](identities.json) include both artifacts' ABI, interface and typed semantics hashes, policy declaration, effects and ProofPlan counts. The [application binding](bind.mjs) checks the active Data2 code hash and the reviewed manifest before encoding. The comparison changes each identity independently and requires rejection. This fixture relies on a reviewed SDK build and matching live Script. It supplies no generic wallet signing or ProtocolBundle admission guarantee.

## Reproduce

Use a full clone. The study script restores the signed revision, its compiler and its metadata in a separate directory.

Use the [repository prerequisites](../../../README.md), Node.js 22.18 or newer and the [stream compiler pin](../stream/compiler.rev). From the repository root run

```sh
./scripts/reference.sh
./research/mixed-bundle/study.sh --stream
CKB_BIN=/absolute/path/to/ckb ./research/mixed-bundle/study.sh --policy-node
```

The final command adds a disposable local node matching [the CKB revision](../../../node/ckb.rev). The helper diagnostic checks the current E2101 boundary separately from the archived deployments. See [the register](../../../CELLSCRIPT_FEEDBACK.md).
