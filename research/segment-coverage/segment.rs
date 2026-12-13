//! Protocol policy stays here. The checker receives a decoded, pinned selection.
use super::*;
use cellscript_artifact_checker::{
    code_origin::SuppliedInputCell,
    transcript::resolved::{IndexRange, Profile, Review, Segment, WitnessRange, review, review_segment_extension},
};
use std::io::Write;

struct Cell {
    point: [u8; 36],
    output: packed::CellOutput,
    data: Bytes,
}

impl Cell {
    fn observation(&self) -> SuppliedInputCell<'_> {
        SuppliedInputCell { out_point: self.point, output: self.output.as_slice(), data: &self.data }
    }

    fn owner(&self) -> Result<[u8; 32]> {
        Ok(self.output.lock().calc_script_hash().as_slice().try_into()?)
    }
}

fn cells(ctx: &Vm, tx: &packed::Transaction) -> Result<Vec<Cell>> {
    tx.raw()
        .inputs()
        .into_iter()
        .map(|input| {
            let point = input.previous_output();
            let (output, data) = ctx.get_cell(&point).context("missing observation")?;
            Ok(Cell { point: point.as_slice().try_into()?, output, data })
        })
        .collect()
}

// verify::check_extras and verify::ranges have independently rebuilt the full
// layouts. Locate each expected message at its own Molecule field boundary.
fn span(tx: &packed::Transaction, slot: usize, field: usize, msg: &[u8]) -> Result<WitnessRange> {
    let w = tx.witnesses().get(slot).context("missing message")?.raw_data();
    let at = 8 + 4 * field;
    let offset = u32::from_le_bytes(w.get(at..at + 4).context("message offset")?.try_into()?)
        .checked_add(4)
        .context("union offset")?;
    let length = msg.len().try_into()?;
    let end = offset.checked_add(length).context("message length")?;
    ensure!(w.get(offset as usize..end as usize) == Some(msg));
    Ok(WitnessRange { slot: slot.try_into()?, offset, length })
}

fn record(label: &str, tx: &packed::Transaction, r: &Review) -> Result<()> {
    let path = Path::new(&std::env::var("RUN_DIR")?).join("coverage.jsonl");
    let line = json!({
        "step":label, "transaction":hex0x(tx.calc_tx_hash().as_slice()),
        "digest":hex0x(&r.digest), "descriptor":r.descriptor, "packed":r.packed_hash,
        "profile":r.coverage.profile,"group":r.coverage.group_inputs,
        "omitted":r.coverage.omitted_slots,"updates":r.coverage.updates.len()
    });
    writeln!(fs::OpenOptions::new().create(true).append(true).open(path)?, "{line}")?;
    Ok(())
}

pub(super) fn ordinary(ctx: &Vm, name: &str, tx: &packed::Transaction, msg: Option<(usize, &[u8])>) -> Result<()> {
    let expected = verify::check_extras(ctx, tx, msg, &[EXTRA], None)?;
    let profile = Profile::ResolvedInputs {
        personalization: if msg.is_some() { *b"ckb-tcob-sighash" } else { *b"ckb-tcob-sgohash" },
        message: msg.map(|(slot, m)| span(tx, slot, 0, m)).transpose()?,
    };
    let resolved = cells(ctx, tx)?;
    let seen: Vec<_> = resolved.iter().map(Cell::observation).collect();
    for (i, cell) in resolved.iter().enumerate() {
        let owner = cell.owner()?;
        if resolved[..i].iter().any(|c| c.output.lock() == cell.output.lock()) {
            continue;
        }
        let r = review(tx.as_slice(), &seen, owner, profile)?;
        ensure!(r.digest == expected && r.coverage.group_inputs[0] == i);
        let w = tx.witnesses().get(i).context("missing ordinary seal")?.raw_data();
        verify::recover(w.last_chunk::<65>().context("seal")?, &r.digest, &cell.output.lock())?;
        record(name, tx, &r)?;
    }
    Ok(())
}

fn selection(tx: &packed::Transaction, index: usize) -> Result<Profile> {
    let msg = message(&[])?;
    let one = IndexRange { start: index.try_into()?, count: 1 };
    let cell_deps = match index {
        0 => IndexRange { start: 0, count: 3 },
        1 => IndexRange { start: 3, count: 0 },
        _ => bail!("unsupported OTX position"),
    };
    Ok(Profile::ResolvedSegment {
        personalization: *b"ckb-tcob-otxhash",
        message: span(tx, index + 1, 4, &msg)?,
        segment: Segment { inputs: one, outputs: one, cell_deps, header_deps: IndexRange { start: 0, count: 0 } },
    })
}

pub(super) fn extension(
    ctx: &Vm,
    before: &packed::Transaction,
    after: &packed::Transaction,
    digests: &[[u8; 32]],
) -> Result<()> {
    let prior = cells(ctx, before)?;
    let all = cells(ctx, after)?;
    ensure!(prior.len() == 1 && all.len() == 2 && digests.len() == 2);
    let old: Vec<_> = prior.iter().map(Cell::observation).collect();
    let mut observed: Vec<_> = all.iter().map(Cell::observation).collect();
    let owner = prior[0].owner()?;
    let head = selection(before, 0)?;
    let tail = selection(after, 1)?;
    ensure!(selection(after, 0)? == head);
    let retained = review_segment_extension(before.as_slice(), &old, after.as_slice(), &observed, owner, head)?;
    let other = review(after.as_slice(), &observed, all[1].owner()?, tail)?;
    ensure!(retained.prior.descriptor != retained.extended.descriptor);
    for (label, tx, r, i) in
        [("prefix", before, &retained.prior, 0), ("retained", after, &retained.extended, 0), ("suffix", after, &other, 1)]
    {
        ensure!(r.digest == digests[i] && r.coverage.group_inputs == [i]);
        let w = tx.witnesses().get(i + 1).context("missing OTX witness")?.raw_data();
        verify::recover(w.last_chunk::<65>().context("OTX seal")?, &r.digest, &all[i].output.lock())?;
        record(label, tx, r)?;
    }
    ensure!(review(after.as_slice(), &observed, owner, tail).is_err());
    observed[0].data = b"changed";
    ensure!(review_segment_extension(before.as_slice(), &old, after.as_slice(), &observed, owner, head).is_err());
    Ok(())
}

pub(super) fn refuse(ctx: &Vm, before: &packed::Transaction, changed: &packed::Transaction, edit: &str) -> Result<()> {
    let prior = cells(ctx, before)?;
    let all = cells(ctx, changed)?;
    let old: Vec<_> = prior.iter().map(Cell::observation).collect();
    let observed: Vec<_> = all.iter().map(Cell::observation).collect();
    let owner = prior[0].owner()?;
    let head = selection(before, 0)?;
    if matches!(edit, "seal" | "count") {
        let original = review(before.as_slice(), &old, owner, head)?;
        let updated = review(changed.as_slice(), &observed, owner, head)?;
        ensure!(original.digest == updated.digest && original.packed_hash != updated.packed_hash);
    }
    ensure!(
        review_segment_extension(before.as_slice(), &old, changed.as_slice(), &observed, owner, head).is_err(),
        "retained {edit}"
    );
    Ok(())
}
