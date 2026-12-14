# Widths and field order in the CPC Type

**Byte comparison passed.** The [candidate](policy.cell) uses Authoring v17
on [CellScript 1cc0aca7](https://github.com/CellScript-Labs/CellScript/commit/1cc0aca72963cfc32ae3f50d6d7341f0986e9873).
It shares the [control](../branch-review/policy/src/main.cell) package
manifest, verifier identity, two signing sites and rotation policy. The
original deployment and receipts belong to the control.

Both source forms produced the same 24,448 bytes in compiled and
independent modes. The ELF SHA-256 was
`6a586df76d0b49a973587195a8cf16a86ae2990aeb1254c5a50a2a78ba82af5a`.
The driver checks the compiler pin and the [receipt archive](../verifier-exits-v17/receipts.sha256),
then compares that digest and byte count with the main Type image at all
five operations on both recorded deployments. This ties the measured
program to the wire reader without attributing a new deployment to it.

## What to compare

The policy accepts an extra WitnessArgs with a present Lock and absent
type fields. It checks the total size, then compares the five words of
`LockEnvelope` in order. Each projection occurs at its own short-circuit
condition. A failed earlier comparison must prevent later reads.

| Quantity | Computation | Bytes |
| --- | --- | ---: |
| Start of Lock payload | Four table words plus the byte count | 20 |
| Identity sent to the verifier | First 20 bytes of a padded key identity | 20 |
| Policy data | Three u64 values and two hashes | 88 |
| BIP340 proof | X-only key, r and s | 96 |
| ECDSA payload | Compressed key and bounded DER bytes | 41 to 104 |
| Maximum witness | Envelope and two pairs of framed ECDSA and fixed BIP340 proofs | 428 |

The [external verifier](../framed-cpc/verifier/src/main.rs) receives
four hexadecimal arguments in order. Their decoded widths are one byte
for the algorithm, the actual proof length, 32 bytes for the digest
and 20 bytes for the key identity. The ECDSA length word stays in the
witness. The selector and digest domain are unchanged. This comparison
keeps the payload copy loop fixed to isolate the cost of field access
and constant evaluation.

## Reproduction

From the repository root, provide complete Git checkouts of both dependencies.

```sh
./research/wire-widths-v17/compare.sh ../CellScript ../ckb-sdk-rust
```

The [driver](compare.sh) exports the [control revision](control.rev)
and its SDK pin, builds the [compiler](compiler.rev) and generates a
fresh package lock for the candidate. It checks both artifacts in
compiled and independent modes and requires all four ELF files to be
byte-identical. Source identities and source maps can differ. A change
to the guest requires a new deployment identity and separate evaluation.
Even an identical ELF does not supply fresh signature, VM or node evidence.
See the [separate process review](../verifier-exits-v17/) for the
checks on actual verifier calls and exits.
