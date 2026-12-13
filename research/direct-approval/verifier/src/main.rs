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
use k256::schnorr::{Signature, VerifyingKey};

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
    let key = VerifyingKey::from_bytes(script.args().raw_data()).ok()?;
    let extra = WitnessArgsReader::from_slice(tx.witnesses().get(2)?.raw_data()).ok()?;
    if extra.input_type().is_some() || extra.output_type().is_some() {
        return None;
    }
    let signature = Signature::try_from(extra.lock().to_opt()?.raw_data()).ok()?;
    let (head, tail) = raw.as_slice().split_at_checked(4)?;
    let message =
        [b"cs-direct-v1".as_slice(), &4u32.to_le_bytes(), head, &0u64.to_le_bytes(), &(tail.len() as u64).to_le_bytes(), tail, b"!"]
            .concat();
    key.verify_raw(&message, &signature).ok()
}
