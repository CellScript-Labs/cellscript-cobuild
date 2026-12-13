// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

use ckb_std::{
    ckb_types::{
        packed::{TransactionReader, WitnessArgsReader},
        prelude::*,
    },
    default_alloc, entry, env, syscalls,
};
use k256::ecdsa::{Signature, VerifyingKey, signature::hazmat::PrehashVerifier};

entry!(main);
default_alloc!();

fn main() -> i8 {
    if env::argv().is_empty() && verify().is_some() { 0 } else { 1 }
}

fn verify() -> Option<()> {
    let mut buf = [0; 4096];
    let len = syscalls::load_transaction(&mut buf, 0).ok()?;
    let tx = TransactionReader::from_slice(buf.get(..len)?).ok()?;
    let raw = tx.raw();
    // The parent checks that its group contains exactly global output zero.
    let script = raw.outputs().get(0)?.type_().to_opt()?;
    let compressed: &[u8; 33] = script.args().raw_data().try_into().ok()?;
    let key = VerifyingKey::from_sec1_bytes(compressed).ok()?;
    let extra = WitnessArgsReader::from_slice(tx.witnesses().get(2)?.raw_data()).ok()?;
    if extra.input_type().is_some() || extra.output_type().is_some() {
        return None;
    }
    let der = extra.lock().to_opt()?.raw_data();
    let signature = Signature::from_der(der).ok()?;
    if signature.normalize_s().is_some() || signature.to_der().as_bytes() != der {
        return None;
    }
    let (head, tail) = raw.as_slice().split_at_checked(4)?;
    let message =
        [b"cs-der-v1".as_slice(), &4u32.to_le_bytes(), head, &0u64.to_le_bytes(), &(tail.len() as u64).to_le_bytes(), tail, b"!"]
            .concat();
    let mut digest = [0; 32];
    let mut hash = blake2b_ref::Blake2bBuilder::new(32).personal(b"ckb-default-hash").build();
    hash.update(&message);
    hash.finalize(&mut digest);
    key.verify_prehash(&digest, &signature).ok()
}
