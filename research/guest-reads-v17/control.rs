// SPDX-License-Identifier: MIT
// The control transactions are the exact saved bodies checked by the node fixture.
// Run each Lock separately, including the peers that the first error can mask.
pub(super) fn control(ctx: &Vm, label: &str, tx: &packed::Transaction, step: &str, rejected: &str) -> Result<()> {
    let inputs = cells(ctx, tx)?;
    let observed: Vec<_> = inputs.iter().map(Cell::observation).collect();
    let mut bad = 0;
    for (i, cell) in inputs.iter().enumerate() {
        if inputs[..i].iter().any(|c| c.output.lock() == cell.output.lock()) {
            continue;
        }
        let profile = match step {
            "payment" => Profile::ResolvedInputs { personalization: *b"ckb-tcob-sgohash", message: None },
            "settlement" => selection(tx, i)?,
            "mint" | "rotate" | "burn" => {
                let slot = usize::from(step == "mint");
                let data = tx.witnesses().get(slot).context("message")?.raw_data();
                ensure!(data.len() >= 16 && data.starts_with(&0xff000001u32.to_le_bytes()));
                let first = u32::from_le_bytes(data[8..12].try_into()?);
                let end = u32::from_le_bytes(data[12..16].try_into()?);
                ensure!(first == 12 && end > first && end as usize + 4 <= data.len());
                let field = WitnessRange { slot: slot as u32, offset: first + 4, length: end - first };
                Profile::ResolvedInputs { personalization: *b"ckb-tcob-sighash", message: Some(field) }
            }
            _ => bail!("unexpected transaction in signing control"),
        };
        let r = review(tx.as_slice(), &observed, cell.owner()?, profile)?;
        let failure = rejected == format!("Inputs[{i}].Lock");
        bad += usize::from(failure);
        guest::check(ctx, label, tx, &r, if failure { 5 } else { 0 })?;
    }
    ensure!(bad == usize::from(rejected.ends_with(".Lock")));
    Ok(())
}
