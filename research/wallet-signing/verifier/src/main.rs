// SPDX-License-Identifier: MIT
//! Host-side verification for the three explicit fixture interfaces.
//! This process only consumes public inputs. The on-chain child uses k256.
use secp256k1::{
    Message, PublicKey, Secp256k1, XOnlyPublicKey,
    ecdsa::{RecoverableSignature, RecoveryId, Signature},
    schnorr,
};
use std::process::ExitCode;

fn hash(bytes: &[u8]) -> [u8; 32] {
    let mut result = [0; 32];
    let mut state = blake2b_ref::Blake2bBuilder::new(32).personal(b"ckb-default-hash").build();
    state.update(bytes);
    state.finalize(&mut result);
    result
}

fn verify(args: &[String]) -> Option<bool> {
    let [profile, owner, digest, proof] = args else { return None };
    let expected: [u8; 20] = hex::decode(owner).ok()?.try_into().ok()?;
    let digest: [u8; 32] = hex::decode(digest).ok()?.try_into().ok()?;
    let proof = hex::decode(proof).ok()?;
    let secp = Secp256k1::verification_only();
    let message = Message::from_digest(digest);
    let identity = match profile.as_str() {
        "der" if (41..=104).contains(&proof.len()) => {
            let (compressed, der) = proof.split_at(33);
            let key = PublicKey::from_slice(compressed).ok()?;
            let sig = Signature::from_der(der).ok()?;
            let mut canonical = sig;
            canonical.normalize_s();
            if key.serialize() != compressed || canonical.serialize_der().as_ref() != der {
                return None;
            }
            secp.verify_ecdsa(&message, &sig, &key).ok()?;
            hash(compressed)
        }
        "bip340" if proof.len() == 96 => {
            let (x, bytes) = proof.split_at(32);
            let key = XOnlyPublicKey::from_byte_array(x.try_into().ok()?).ok()?;
            let sig = schnorr::Signature::from_byte_array(bytes.try_into().ok()?);
            secp.verify_schnorr(&sig, &digest, &key).ok()?;
            hash(x)
        }
        "wallet" if proof.len() == 65 => {
            let recid = RecoveryId::try_from(i32::from(proof[64])).ok()?;
            let sig = RecoverableSignature::from_compact(&proof[..64], recid).ok()?;
            let key = secp.recover_ecdsa(&message, &sig).ok()?;
            secp.verify_ecdsa(&message, &sig.to_standard(), &key).ok()?;
            hash(&key.serialize())
        }
        _ => return None,
    };
    Some(identity[..20] == expected)
}

fn main() -> ExitCode {
    match verify(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Some(true) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
