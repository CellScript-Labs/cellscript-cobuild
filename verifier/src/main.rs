// SPDX-License-Identifier: MIT
//! Hash the selected transcript and verify its seal with the pinned auth library.
//! The calling Lock selects the witnesses, owner and four starting coordinates.
#![no_std]
#![no_main]

use ckb_auth_rs::{
    ckb_auth::{ckb_auth, CkbEntryType},
    AuthAlgorithmIdType, CkbAuthType, EntryCategoryType,
};
use ckb_std::{
    ckb_constants::Source,
    ckb_types::{core::ScriptHashType, prelude::*},
    env,
    high_level::{load_cell, load_cell_data, load_script_hash, load_transaction, load_tx_hash, load_witness, QueryIter},
};
use ckb_transaction_cobuild::{
    blake2b::{new_otx_blake2b, new_sighash_all_blake2b, new_sighash_all_only_blake2b, Blake2b},
    schemas::{
        basic::OtxReader,
        top_level::{WitnessLayoutReader, WitnessLayoutUnionReader as Layout},
    },
};

ckb_std::entry!(main);
use ckb_gen_types::prelude::Unpack;
use ckb_std::default_alloc;
default_alloc!();

fn auth(owner: [u8; 20], seal: &[u8], hash: Blake2b) -> bool {
    let mut digest = [0; 32];
    hash.finalize(&mut digest);
    verify(owner, seal, &digest)
}

fn verify(owner: [u8; 20], seal: &[u8], digest: &[u8; 32]) -> bool {
    let id = CkbAuthType { algorithm_id: AuthAlgorithmIdType::Ckb, pubkey_hash: owner };
    let entry = CkbEntryType {
        code_hash: [
            0x90, 0x17, 0xda, 0xdb, 0x54, 0x93, 0xe6, 0x31, 0x7d, 0xa3, 0xba, 0xb8, 0xa1, 0x45, 0x68, 0x51, 0xd4, 0x50, 0x43, 0xff,
            0x70, 0x1d, 0x64, 0x55, 0xa0, 0x3a, 0xbd, 0xab, 0xca, 0xd9, 0x9e, 0x3e,
        ],
        hash_type: ScriptHashType::Data1,
        entry_category: EntryCategoryType::DynamicLinking,
    };
    ckb_auth(&entry, &id, seal, digest).is_ok()
}

fn input(hash: &mut Blake2b, i: usize) -> Option<()> {
    hash.update(load_cell(i, Source::Input).ok()?.as_slice());
    let data = load_cell_data(i, Source::Input).ok()?;
    hash.update(&(data.len() as u32).to_le_bytes());
    hash.update(&data);
    Some(())
}

fn all(owner: [u8; 20], seal: &[u8], message: u32) -> Option<bool> {
    let mut hash = if message == u32::MAX {
        new_sighash_all_only_blake2b()
    } else {
        let w = load_witness(message as usize, Source::Input).ok()?;
        let mut h = new_sighash_all_blake2b();
        let Layout::SighashAll(full) = WitnessLayoutReader::from_slice(&w).ok()?.to_enum() else { return None };
        h.update(full.message().as_slice());
        h
    };
    hash.update(&load_tx_hash().ok()?);
    let inputs = load_transaction().ok()?.raw().inputs().len();
    for i in 0..inputs {
        input(&mut hash, i)?;
    }
    for w in QueryIter::new(load_witness, Source::Input).skip(inputs) {
        hash.update(&(w.len() as u32).to_le_bytes());
        hash.update(&w);
    }
    Some(auth(owner, seal, hash))
}

fn segment(owner: [u8; 20], otx: OtxReader, starts: [usize; 4]) -> Option<bool> {
    let mut h = new_otx_blake2b();
    let raw = load_transaction().ok()?.raw();
    h.update(otx.message().as_slice());
    let counts: [u32; 4] =
        [otx.input_cells().unpack(), otx.output_cells().unpack(), otx.cell_deps().unpack(), otx.header_deps().unpack()];
    h.update(&counts[0].to_le_bytes());
    for (i, cell) in raw.inputs().into_iter().enumerate().skip(starts[0]).take(counts[0] as usize) {
        h.update(cell.as_slice());
        input(&mut h, i)?;
    }
    h.update(&counts[1].to_le_bytes());
    for (cell, data) in raw.outputs().into_iter().zip(raw.outputs_data()).skip(starts[1]).take(counts[1] as usize) {
        h.update(cell.as_slice());
        h.update(data.as_slice());
    }
    h.update(&counts[2].to_le_bytes());
    for dep in raw.cell_deps().into_iter().skip(starts[2]).take(counts[2] as usize) {
        h.update(dep.as_slice());
    }
    h.update(&counts[3].to_le_bytes());
    for dep in raw.header_deps().into_iter().skip(starts[3]).take(counts[3] as usize) {
        h.update(dep.as_slice());
    }
    let mut digest = [0; 32];
    h.finalize(&mut digest);
    let identity = load_script_hash().ok()?;
    Some(otx.seals().iter().any(|pair| pair.script_hash().as_slice() == identity && verify(owner, pair.seal().raw_data(), &digest)))
}

fn arg<const N: usize>(i: usize) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    hex::decode_to_slice(env::argv().get(i)?.to_bytes(), &mut bytes).ok()?;
    Some(bytes)
}

fn check() -> Option<bool> {
    if env::argv().len() != 4 {
        return None;
    }
    let owner = arg(0)?;
    let slot = u32::from_le_bytes(arg(1)?);
    let message = u32::from_le_bytes(arg(2)?);
    let cursor = arg::<32>(3)?;
    let raw = load_witness(slot as usize, Source::Input).ok()?;
    match WitnessLayoutReader::from_slice(&raw).ok()?.to_enum() {
        Layout::SighashAll(s) if message == slot => all(owner, s.seal().raw_data(), message),
        Layout::SighashAllOnly(s) => all(owner, s.seal().raw_data(), message),
        Layout::Otx(s) if message == slot => {
            let mut starts = [0; 4];
            for (start, bytes) in starts.iter_mut().zip(cursor.chunks_exact(8)) {
                *start = usize::from_le_bytes(bytes.try_into().ok()?);
            }
            segment(owner, s, starts)
        }
        _ => None,
    }
}

fn main() -> i8 {
    if check() == Some(true) {
        0
    } else {
        1
    }
}
