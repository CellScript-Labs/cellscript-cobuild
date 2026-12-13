// SPDX-License-Identifier: MIT
//! Application policy for two externally encoded OTX ranges.
use super::*;
use cellscript_artifact_checker::{
    code_origin::SuppliedInputCell,
    transcript::resolved::{IndexRange, Profile, Segment, WitnessRange, review, review_segment_extension},
};
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};
use std::io::Write;

fn check_seal(bytes: &[u8], digest: [u8; 32], lock: &packed::Script) -> Result<()> {
    ensure!(bytes.len() == 65);
    let sig = RecoverableSignature::from_compact(&bytes[..64], RecoveryId::try_from(i32::from(bytes[64]))?)?;
    let key = Secp256k1::new().recover_ecdsa(&Message::from_digest(digest), &sig)?;
    ensure!(&ckb_hash(&key.serialize())[..20] == lock.args().raw_data().as_ref(), "wrong owner");
    Ok(())
}

// The second signer receives an exact reserved slot. No byte from the first
// witness can be moved, replaced or reconstructed from a private key.
pub(crate) fn proposal(prefix: &Value, body: &Value, payment: &Value) -> Result<Value> {
    let mut tx = body.clone();
    let second = resolved((payment, 1))?.0.lock();
    tx["witnesses"] = prefix["witnesses"].clone();
    let slots = tx["witnesses"].as_array_mut().context("prefix slots")?;
    ensure!(slots.len() == 2);
    slots.push(json!(hex0x(&segment(&message(&[])?, second.calc_script_hash().as_slice(), &[0; 65], 0))));
    Ok(tx)
}

pub(crate) fn check(prefix: &Value, next: &Value, payment: &Value, signed: bool) -> Result<()> {
    let parent = packed_tx(&payment["tx"])?;
    let before = packed_tx(prefix)?;
    let after = packed_tx(next)?;
    ensure!(payment["status"]["status"] == "committed" && payment["tx_hash"] == hex0x(parent.calc_tx_hash().as_slice()));
    ensure!(before.raw().inputs().len() == 1 && after.raw().inputs().len() == 2);
    ensure!(before.raw().outputs().len() == 1 && after.raw().outputs().len() == 2);
    ensure!(before.witnesses().len() == 2 && after.witnesses().len() == 3);
    ensure!(before.witnesses().get(0).unwrap().raw_data().as_ref() == start());
    ensure!(after.raw().cell_deps().len() == 3 && after.raw().header_deps().is_empty());
    let cells = [resolved((payment, 0))?, resolved((payment, 1))?];
    let locks = [cells[0].0.lock(), cells[1].0.lock()];
    let expected = ckb_hash(&fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/otx-lock.elf"))?);
    ensure!(locks[0] != locks[1]);
    let mut supplied = Vec::new();
    let mut signatures = Vec::new();
    let mut profiles = Vec::new();
    let msg = message(&[])?;
    for (i, lock) in locks.iter().enumerate() {
        ensure!(lock.code_hash().as_slice() == expected && lock.hash_type().as_slice() == [4]);
        let point = packed::OutPoint::new(parent.calc_tx_hash(), i as u32);
        supplied.push(SuppliedInputCell {
            out_point: point.as_slice().try_into()?,
            output: cells[i].0.as_slice(),
            data: &cells[i].1,
        });
        let w = after.witnesses().get(i + 1).context("slot")?.raw_data();
        let seal = w.last_chunk::<65>().context("proof")?;
        let deps = if i == 0 { 3 } else { 0 };
        ensure!(w.as_ref() == segment(&msg, lock.calc_script_hash().as_slice(), seal, deps));
        signatures.push(*seal);
        // The OTX union tag precedes the table. Its fifth offset selects the message.
        let offset = u32::from_le_bytes(w[24..28].try_into()?) + 4;
        ensure!(w.get(offset as usize..offset as usize + msg.len()) == Some(msg.as_slice()));
        let one = IndexRange { start: i as u32, count: 1 };
        profiles.push(Profile::ResolvedSegment {
            personalization: *b"ckb-tcob-otxhash",
            message: WitnessRange { slot: i as u32 + 1, offset, length: msg.len().try_into()? },
            segment: Segment {
                inputs: one,
                outputs: one,
                cell_deps: IndexRange { start: if i == 0 { 0 } else { 3 }, count: deps as u32 },
                header_deps: IndexRange { start: 0, count: 0 },
            },
        });
    }
    let pair = review_segment_extension(
        before.as_slice(),
        &supplied[..1],
        after.as_slice(),
        &supplied,
        locks[0].calc_script_hash().unpack(),
        profiles[0].clone(),
    )?;
    let second = review(after.as_slice(), &supplied, locks[1].calc_script_hash().unpack(), profiles[1].clone())?;
    ensure!(pair.prior.descriptor != pair.extended.descriptor && pair.prior.digest == pair.extended.digest);
    check_seal(&signatures[0], pair.prior.digest, &locks[0])?;
    if signed {
        check_seal(&signatures[1], second.digest, &locks[1])?;
    } else {
        ensure!(signatures[1] == [0; 65]);
    }
    let dir = Path::new(&std::env::var("RUN_DIR")?).canonicalize()?;
    let row = json!({"signed": signed, "payment": payment["tx_hash"], "first":pair, "second":second});
    let path = dir.join("current.json");
    fs::write(&path, serde_json::to_vec(&json!({"row":row,"before":prefix,"after":next,"payment":payment}))?)?;
    let status =
        Command::new("node").arg("--experimental-strip-types").arg(std::env::var("SESSION_CHECK")?).arg(&path).status()?;
    ensure!(status.success(), "wallet review failed");
    fs::remove_file(&path)?;
    let name = if cfg!(test) { "replay.jsonl" } else { "dispatch.jsonl" };
    writeln!(fs::OpenOptions::new().create(true).append(true).open(dir.join(name))?, "{row}")?;
    Ok(())
}
