// SPDX-License-Identifier: MIT
//! Reproduce this fixture's messages from guest-delivered bytes in protocol order.
use super::*;
use cellscript_artifact_checker::transcript::resolved::{Column, Frame, Source, Update};
use delivery::Cursor;

struct MessageBytes<'a> {
    updates: &'a [Update],
    digest: blake2b_simd::State,
}

impl<'a> MessageBytes<'a> {
    fn new(personal: &[u8; 16], r: &'a Review) -> Self {
        Self {
            updates: &r.coverage.updates,
            digest: blake2b_simd::Params::new().hash_length(32).personal(personal).to_state(),
        }
    }
    fn push(&mut self, source: Source, frame: Frame, bytes: &[u8]) -> Result<()> {
        let (expected, rest) = self.updates.split_first().context("missing checker update")?;
        ensure!(expected.source == source && expected.frame == frame);
        ensure!(expected.bytes == bytes.len() && expected.payload_hash == hex::encode(ckb_hash(bytes)));
        match frame {
            Frame::U32Le => {
                self.digest.update(&u32::try_from(bytes.len())?.to_le_bytes());
            }
            Frame::None => (),
            Frame::U64Le => {
                self.digest.update(&u64::try_from(bytes.len())?.to_le_bytes());
            }
        }
        self.digest.update(bytes);
        self.updates = rest;
        Ok(())
    }

    fn finish(self, r: &Review, field: &[u8], lock: &packed::Script, exit: i8) -> Result<()> {
        ensure!(self.updates.is_empty());
        let digest = self.digest.finalize();
        ensure!(digest.as_bytes() == r.digest);
        let valid = verify::recover(field.last_chunk::<65>().context("missing seal")?, digest.as_bytes(), lock).is_ok();
        ensure!(valid == (exit == 0));
        Ok(())
    }
}

fn word(data: &[u8], offset: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(data.get(offset..offset + 4).context("missing word")?.try_into()?))
}

fn message(field: &[u8], slot: usize, position: usize, msg: &mut MessageBytes<'_>) -> Result<()> {
    // The first four bytes identify the union arm. Table offsets are relative to its body.
    let offset = word(field, 8 + position * 4)?.checked_add(4).context("table start")?;
    let end = word(field, 12 + position * 4)?.checked_add(4).context("table end")?;
    let value = field.get(offset as usize..end as usize).context("message field bounds")?;
    let range = WitnessRange { slot: slot.try_into()?, offset, length: value.len().try_into()? };
    msg.push(Source::WitnessRange { range }, Frame::None, value)
}

fn ordinary(
    cursor: &mut Cursor<'_>,
    resolved: &ResolvedTransaction,
    r: &Review,
    lock: &packed::Script,
    exit: i8,
) -> Result<()> {
    let tx = resolved.transaction.data();
    let group = &r.coverage.group_inputs;
    let local = cursor.witnesses(&tx, Some(group))?;
    ensure!(local.iter().skip(1).all(Vec::is_empty));
    let fields = cursor.witnesses(&tx, None)?;
    let mut selected = fields.iter().enumerate().filter(|(_, w)| word(w, 0).ok() == Some(0xff000001));
    let one = selected.next();
    ensure!(selected.next().is_none());
    let domain = if one.is_some() {
        b"ckb-tcob-sighash"
    } else {
        // The pinned iterator also asks for a second match after exhausting the first scan.
        cursor.part([2074, 1, fields.len() as u64, 0], 0, 256, None)?;
        b"ckb-tcob-sgohash"
    };
    ensure!(matches!(&r.coverage.profile,Profile::ResolvedInputs{personalization,..} if personalization == domain));
    let mut msg = MessageBytes::new(domain, r);
    if let Some((slot, w)) = one {
        message(w, slot, 0, &mut msg)?;
    }
    let hash = cursor.part([2061, 0, 0, 0], 0, 32, Some(tx.calc_tx_hash().as_slice()))?;
    msg.push(Source::TransactionHash {}, Frame::None, &hash)?;
    let offsets = cursor.part([2051, 0, 0, 0], 28, 8, Some(tx.as_slice()))?;
    let width = word(&offsets, 4)?.checked_sub(word(&offsets, 0)?).context("input vector")?;
    ensure!(width as usize == 4 + 44 * resolved.resolved_inputs.len());
    for (index, input) in resolved.resolved_inputs.iter().enumerate() {
        msg.push(Source::ResolvedCell { index }, Frame::None, &cursor.output(input, index)?)?;
        msg.push(Source::InputData { index }, Frame::U32Le, &cursor.data(input, index)?)?;
    }
    let extras = cursor.witnesses(&tx, None)?;
    for (slot, w) in extras.iter().enumerate().skip(resolved.resolved_inputs.len()) {
        msg.push(Source::Extra { slot }, Frame::U32Le, w)?;
    }
    let seal = cursor.seal_head(&local[0])?;
    ensure!(seal == fields[group[0]]);
    cursor.load([2052, 0, 0, 0], lock.as_slice())?;
    msg.finish(r, &seal, lock, exit)?;
    cursor.library(&resolved.resolved_cell_deps)
}

fn order(
    cursor: &mut Cursor<'_>,
    resolved: &ResolvedTransaction,
    r: &Review,
    lock: &packed::Script,
    exit: i8,
) -> Result<()> {
    let tx = resolved.transaction.data();
    let cells = &resolved.resolved_inputs;
    let [head] = r.coverage.group_inputs[..] else { bail!("expected one owner per segment") };
    ensure!(cells.len() <= 2 && head < cells.len());
    cursor.load([2052, 0, 0, 0], lock.as_slice())?;
    cursor.part([2062, 0, 0, 0], 0, 32, Some(lock.calc_script_hash().as_slice()))?;
    let fields = cursor.witnesses(&tx, None)?;
    ensure!(fields.len() == cells.len() + 1 && fields[0] == wire::start());
    let bytes = cursor.load([2051, 0, 0, 0], tx.as_slice())?;
    let packed = packed::Transaction::from_slice(&bytes)?;
    let raw = packed.raw();
    let mut first_dep = 0;
    for (index, w) in fields.iter().skip(1).enumerate() {
        ensure!(word(w, 0)? == 0xff000003);
        ensure!(packed.witnesses().get(index + 1).context("order")?.raw_data().as_ref() == w);
        let counts = [word(w, 32)?, word(w, 36)?, word(w, 40)?, word(w, 44)?];
        ensure!(counts == [1, 1, if index == 0 { 3 } else { 0 }, 0]);
        // QueryIter starts at zero for each segment and skips earlier inputs.
        let mut owner = Vec::new();
        for i in 0..=index {
            owner = cursor.lock_hash(cells, i)?;
        }
        let selected = owner == lock.calc_script_hash().as_slice();
        ensure!(selected == (index == head));
        if selected {
            let domain = b"ckb-tcob-otxhash";
            ensure!(
                matches!(&r.coverage.profile,Profile::ResolvedSegment{personalization,..} if personalization == domain)
            );
            let mut msg = MessageBytes::new(domain, r);
            message(w, index + 1, 4, &mut msg)?;
            msg.push(Source::Count { column: Column::Inputs }, Frame::None, &counts[0].to_le_bytes())?;
            msg.push(Source::Input { index }, Frame::None, raw.inputs().get(index).context("input")?.as_slice())?;
            for (i, cell) in cells.iter().enumerate().take(index + 1) {
                let output = cursor.output(cell, i)?;
                if i == index {
                    msg.push(Source::ResolvedCell { index }, Frame::None, &output)?;
                }
            }
            for (i, cell) in cells.iter().enumerate().take(index + 1) {
                let data = cursor.data(cell, i)?;
                if i == index {
                    msg.push(Source::InputData { index }, Frame::U32Le, &data)?;
                }
            }
            msg.push(Source::Count { column: Column::Outputs }, Frame::None, &counts[1].to_le_bytes())?;
            msg.push(Source::Output { index }, Frame::None, raw.outputs().get(index).context("output")?.as_slice())?;
            msg.push(
                Source::OutputData { index },
                Frame::U32Le,
                &raw.outputs_data().get(index).context("output data")?.raw_data(),
            )?;
            msg.push(Source::Count { column: Column::CellDeps }, Frame::None, &counts[2].to_le_bytes())?;
            for index in first_dep..first_dep + counts[2] as usize {
                msg.push(
                    Source::CellDep { index },
                    Frame::None,
                    raw.cell_deps().get(index).context("dep")?.as_slice(),
                )?;
            }
            msg.push(Source::Count { column: Column::HeaderDeps }, Frame::None, &counts[3].to_le_bytes())?;
            msg.finish(r, w, lock, exit)?;
            cursor.library(&resolved.resolved_cell_deps)?;
            // The upstream all() stops scanning as soon as verification fails.
            if exit != 0 {
                return Ok(());
            }
        }
        first_dep += counts[2] as usize;
    }
    ensure!(first_dep == raw.cell_deps().len() && raw.header_deps().is_empty());
    Ok(())
}

// The pinned standard Lock counts inputs using zero-sized Since queries.
// Both fixtures have one owner input and at most one additional input.
fn standard(
    cursor: &mut Cursor<'_>,
    resolved: &ResolvedTransaction,
    r: &Review,
    lock: &packed::Script,
    exit: i8,
) -> Result<()> {
    let [slot] = r.coverage.group_inputs[..] else { bail!("expected a single standard input") };
    let tx = resolved.transaction.data();
    let count = resolved.resolved_inputs.len();
    ensure!((1..=2).contains(&count) && tx.witnesses().len() == 2 * count - 1);
    let scope = delivery::GROUP;
    let size = 32 * 1024;
    cursor.part([2052, 0, 0, 0], 0, size, Some(lock.as_slice()))?;
    let actual = tx.witnesses().get(slot).context("standard field")?.raw_data();
    let mut field = cursor.part([2074, scope, 0, 0], 0, size, Some(&actual))?;
    let table = packed::WitnessArgs::from_slice(&field)?;
    let seal = table.lock().to_opt().context("missing seal")?.raw_data();
    let offset = word(&field, 4)?.checked_add(4).context("offset")? as usize;
    ensure!(seal.len() == 65 && field.get(offset..offset + 65) == Some(seal.as_ref()));
    field[offset..offset + 65].fill(0);
    let mut msg = MessageBytes::new(b"ckb-default-hash", r);
    let hash = cursor.part([2061, 0, 0, 0], 0, 32, Some(tx.calc_tx_hash().as_slice()))?;
    msg.push(Source::TransactionHash {}, Frame::None, &hash)?;
    msg.push(Source::GroupHead { slot, zero_offset: offset, zero_bytes: 65 }, Frame::U64Le, &field)?;
    cursor.part([2074, scope, 1, 0], 0, size, None)?;
    for index in [4, 2, 1] {
        let since = tx.raw().inputs().get(index).map(|i| i.since());
        cursor.part([2083, 1, index as u64, 1], 0, 0, since.as_ref().map(|s| s.as_slice()))?;
    }
    for slot in count..tx.witnesses().len() {
        let w = tx.witnesses().get(slot).context("extra")?.raw_data();
        let bytes = cursor.part([2074, 1, slot as u64, 0], 0, size, Some(&w))?;
        msg.push(Source::Extra { slot }, Frame::U64Le, &bytes)?;
    }
    cursor.part([2074, 1, tx.witnesses().len() as u64, 0], 0, size, None)?;
    msg.finish(r, &seal, lock, exit)?;
    cursor.curve(&resolved.resolved_cell_deps)
}

pub(super) fn check(rows: &[Read], resolved: &ResolvedTransaction, r: &Review, exit: i8) -> Result<()> {
    let head = r.coverage.group_inputs[0];
    let lock = resolved.resolved_inputs[head].cell_output.lock();
    let mut cursor = Cursor { pending: rows };
    match r.coverage.profile {
        Profile::SecpSighash {} => standard(&mut cursor, resolved, r, &lock, exit)?,
        Profile::ResolvedInputs { .. } => ordinary(&mut cursor, resolved, r, &lock, exit)?,
        Profile::ResolvedSegment { .. } => order(&mut cursor, resolved, r, &lock, exit)?,
        _ => bail!("unsupported profile"),
    }
    ensure!(cursor.pending.is_empty());
    Ok(())
}
