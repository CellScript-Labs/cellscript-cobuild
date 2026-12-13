// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

// Disposable CPC verifier. The parent selects the digest, owner and
// proof by checking the on-chain policy and the complete witness layout.
use ckb_std::{default_alloc, entry, env};
use k256::{
    ecdsa::{self, signature::hazmat::PrehashVerifier},
    schnorr,
};

entry!(main);
default_alloc!();

fn main() -> i8 {
    if verify().is_some() { 0 } else { 1 }
}

fn decode<'a>(arg: &env::Arg, storage: &'a mut [u8]) -> Option<&'a [u8]> {
    let bytes = arg.to_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let result = storage.get_mut(..bytes.len() / 2)?;
    let digit = |b| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    for (out, pair) in result.iter_mut().zip(bytes.chunks_exact(2)) {
        *out = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(result)
}

fn verify() -> Option<()> {
    let [selector, proof, message, expected] = env::argv() else {
        return None;
    };
    let mut buf = [0u8; 104];
    let seal = decode(proof, &mut buf)?;
    let mut digest = [0u8; 32];
    if decode(message, &mut digest)?.len() != 32 {
        return None;
    }
    let mut owner = [0u8; 20];
    if decode(expected, &mut owner)?.len() != 20 {
        return None;
    }
    let pubkey = match selector.to_bytes() {
        b"00" => {
            let (compressed, der) = seal.split_at_checked(33)?;
            let key = ecdsa::VerifyingKey::from_sec1_bytes(compressed).ok()?;
            if key.to_encoded_point(true).as_bytes() != compressed {
                return None;
            }
            let signature = ecdsa::Signature::from_der(der).ok()?;
            if signature.normalize_s().is_some() || signature.to_der().as_bytes() != der {
                return None;
            }
            key.verify_prehash(&digest, &signature).ok()?;
            compressed
        }
        b"07" => {
            let (x, sig) = seal.split_at_checked(32)?;
            let key = schnorr::VerifyingKey::from_bytes(x).ok()?;
            let signature = schnorr::Signature::try_from(sig).ok()?;
            key.verify_raw(&digest, &signature).ok()?;
            x
        }
        _ => return None,
    };
    let mut hash = [0u8; 32];
    let mut state = blake2b_ref::Blake2bBuilder::new(32).personal(b"ckb-default-hash").build();
    state.update(pubkey);
    state.finalize(&mut hash);
    (hash[..20] == owner).then_some(())
}
