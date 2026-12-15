//! Recover signatures from packed witnesses with a second BLAKE2b implementation.
use super::*;
use ckb_testtool::context::Context as Vm;
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};

fn hasher(domain: &[u8]) -> blake2b_simd::State {
    blake2b_simd::Params::new().hash_length(32).personal(domain).to_state()
}

pub(crate) fn recover(seal: &[u8], digest: &[u8], lock: &packed::Script) -> Result<()> {
    ensure!(seal.len() == 65);
    let sig = RecoverableSignature::from_compact(&seal[..64], RecoveryId::try_from(i32::from(seal[64]))?)?;
    let pk = Secp256k1::new().recover_ecdsa(&Message::from_digest(digest.try_into()?), &sig)?;
    ensure!(lock.args().raw_data().as_ref() == &ckb_hash(&pk.serialize())[..20], "signer mismatch");
    Ok(())
}

fn witness_data(tx: &packed::Transaction, index: usize) -> Result<ckb_types::bytes::Bytes> {
    Ok(tx.witnesses().get(index).context("missing witness")?.raw_data())
}

// The on-chain reference forms its digest from the input CellOutputs, not the CellInputs.
// In both layouts packed Bytes already include the u32 byte count.
pub fn ordinary(ctx: &Vm, tx: &packed::Transaction, message: Option<(usize, &[u8])>, extra: &[u8]) -> Result<()> {
    check_signers(ctx, tx, message, extra, None)
}

// A negative control can keep a single stale signature. Check every other signer.
pub fn check_signers(
    ctx: &Vm,
    tx: &packed::Transaction,
    message: Option<(usize, &[u8])>,
    extra: &[u8],
    stale: Option<usize>,
) -> Result<()> {
    check_extras(ctx, tx, message, &[extra], stale).map(drop)
}

pub fn check_extras(
    ctx: &Vm,
    tx: &packed::Transaction,
    message: Option<(usize, &[u8])>,
    extras: &[&[u8]],
    stale: Option<usize>,
) -> Result<[u8; 32]> {
    let inputs = tx.raw().inputs();
    let count = inputs.len();
    ensure!(tx.witnesses().len() == count + extras.len());
    let mut h = match message {
        Some((_, msg)) => {
            let mut h = hasher(b"ckb-tcob-sighash");
            h.update(msg);
            h
        }
        None => hasher(b"ckb-tcob-sgohash"),
    };
    h.update(tx.calc_tx_hash().as_slice());
    let mut locks = vec![];
    for input in inputs {
        let (cell, data) = ctx.get_cell(&input.previous_output()).context("unresolved input")?;
        h.update(cell.as_slice());
        h.update(data.pack().as_slice());
        locks.push(cell.lock());
    }
    for (i, expected) in extras.iter().enumerate() {
        let item = tx.witnesses().get(count + i).context("missing extra")?;
        ensure!(item.raw_data().as_ref() == *expected, "unexpected Co-Build extra at witness {}", count + i);
        h.update(item.as_slice());
    }
    let digest = h.finalize();
    let mut groups = 0;
    for (i, lock) in locks.iter().enumerate() {
        let w = witness_data(tx, i)?;
        if locks[..i].contains(lock) {
            ensure!(w.is_empty());
            continue;
        }
        groups += 1;
        let msg = message.filter(|(index, _)| *index == i).map(|(_, m)| m);
        let sig = w.last_chunk::<65>().context("signature")?;
        ensure!(w.as_ref() == layout(msg, sig));
        let recovery = recover(sig, digest.as_bytes(), lock);
        if stale == Some(i) {
            ensure!(recovery.is_err(), "expected stale seal");
        } else {
            recovery?;
        }
    }
    ensure!(groups == if count == 1 { 1 } else { 2 });
    Ok(digest.as_bytes().try_into()?)
}

pub fn ranges(ctx: &Vm, tx: &packed::Transaction, count: usize) -> Result<Vec<[u8; 32]>> {
    let raw = tx.raw();
    ensure!((1..=2).contains(&count));
    ensure!(
        raw.inputs().len() == count
            && raw.outputs().len() == count
            && raw.outputs_data().len() == count
            && raw.header_deps().is_empty()
    );
    ensure!(tx.witnesses().len() == count + 1 && witness_data(tx, 0)?.as_ref() == start());
    let mut cursor = 0;
    let mut digests = vec![];
    for i in 0..count {
        let w = witness_data(tx, i + 1)?;
        let sig = w.last_chunk::<65>().context("OTX seal")?;
        let input = raw.inputs().get(i).unwrap();
        let (cell, data) = ctx.get_cell(&input.previous_output()).context("missing OTX source")?;
        let dep_count = if i == 0 { raw.cell_deps().len() } else { 0 };
        let msg = message(&[])?;
        ensure!(w.as_ref() == segment(&msg, cell.lock().calc_script_hash().as_slice(), sig, dep_count));
        let mut h = hasher(b"ckb-tcob-otxhash");
        h.update(&msg).update(&1u32.to_le_bytes()).update(input.as_slice());
        h.update(cell.as_slice()).update(data.pack().as_slice());
        h.update(&1u32.to_le_bytes()).update(raw.outputs().get(i).unwrap().as_slice());
        h.update(raw.outputs_data().get(i).unwrap().as_slice());
        h.update(&(dep_count as u32).to_le_bytes());
        for _ in 0..dep_count {
            h.update(raw.cell_deps().get(cursor).context("missing signed dep")?.as_slice());
            cursor += 1;
        }
        h.update(&0u32.to_le_bytes());
        let digest = h.finalize();
        recover(sig, digest.as_bytes(), &cell.lock())?;
        digests.push(digest.as_bytes().try_into()?);
    }
    ensure!(cursor == raw.cell_deps().len());
    Ok(digests)
}

#[test]
fn personalization_is_part_of_the_hash_state() {
    let payload = b"abc";
    let mut outputs = std::collections::HashSet::new();
    for domain in [b"ckb-tcob-sighash", b"ckb-tcob-sgohash", b"ckb-tcob-otxhash"] {
        let mut a = blake2b_ref::Blake2bBuilder::new(32).personal(domain).build();
        a.update(payload);
        let mut digest = [0u8; 32];
        a.finalize(&mut digest);
        let b = hasher(domain).update(payload).finalize();
        assert_eq!(digest, b.as_bytes());
        assert_ne!(digest, ckb_hash(payload));
        assert_ne!(digest, ckb_hash(&[domain.as_slice(), payload].concat()));
        assert!(outputs.insert(digest));
        println!("{} {}", std::str::from_utf8(domain).unwrap(), hex0x(&digest));
    }
}
