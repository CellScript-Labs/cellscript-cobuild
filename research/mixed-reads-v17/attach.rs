// SPDX-License-Identifier: MIT
use super::*;
use cellscript_artifact_checker::{
    code_origin::SuppliedInputCell,
    transcript::resolved::{Profile, Review, WitnessRange, review},
};
use std::io::Write;
#[path = "guest.rs"]
mod guest;

pub(super) fn run(ctx: &Vm, label: &str, tx: &packed::Transaction, target: &str, expected: i8) -> Result<()> {
    let inputs = tx
        .raw()
        .inputs()
        .into_iter()
        .map(|input| {
            let point = input.previous_output();
            let (output, data) = ctx.get_cell(&point).context("unresolved input")?;
            Ok((point, output, data))
        })
        .collect::<Result<Vec<_>>>()?;
    let supplied = inputs
        .iter()
        .map(|(point, output, data)| {
            Ok(SuppliedInputCell { out_point: point.as_slice().try_into()?, output: output.as_slice(), data })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut failed = false;
    for (i, (_, cell, _)) in inputs.iter().enumerate() {
        let lock = cell.lock();
        let standard = hex0x(lock.code_hash().as_slice()) == SECP;
        let profile = if standard {
            Profile::SecpSighash {}
        } else {
            Profile::ResolvedInputs { personalization: *b"ckb-tcob-sgohash", message: None }
        };
        let r = review(tx.as_slice(), &supplied, lock.calc_script_hash().as_slice().try_into()?, profile)?;
        ensure!(r.coverage.group_inputs == [i]);
        let exit = if target == format!("Inputs[{i}].Lock") {
            ensure!(expected == if standard { -31 } else { 5 });
            failed = true;
            expected
        } else {
            0
        };
        guest::check(ctx, label, tx, &r, exit)?;
    }
    ensure!(failed == target.ends_with(".Lock"));
    Ok(())
}

// The existing node control replaces the entire table, including the Type
// operation. This VM-only control changes the seal while keeping that operation.
pub(super) fn seal_only(ctx: &Vm, tx: &packed::Transaction, stale: &packed::Transaction) -> Result<()> {
    let mut fields = tx.witnesses().into_iter().collect::<Vec<_>>();
    let current = packed::WitnessArgs::from_slice(&fields[0].raw_data())?;
    let other = packed::WitnessArgs::from_slice(&stale.witnesses().get(0).context("stale head")?.raw_data())?;
    ensure!(other.lock().as_slice() != current.lock().as_slice());
    ensure!(other.input_type().as_slice() != current.input_type().as_slice());
    let changed = current.as_builder().lock(other.lock()).build();
    fields[0] = changed.as_bytes().pack();
    let candidate = tx.clone().as_builder().witnesses(fields.pack()).build();
    ensure!(tx.raw().as_slice() == candidate.raw().as_slice());
    run(ctx, "standard seal only", &candidate, "Inputs[0].Lock", -31)?;
    let error = ctx.verify_tx(&candidate.into_view(), CEILING).expect_err("stale seal passed").to_string();
    ensure!(error.contains("Inputs[0].Lock") && error.contains(&SECP[2..]) && error.contains("error code -31 "));
    Ok(())
}
