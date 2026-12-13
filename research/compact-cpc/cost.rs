// SPDX-License-Identifier: MIT
//! Separate synthetic CKB-VM states. No generated fixture keys leave the test.
use super::*;

fn paired(ctx: &Vm, auth: &[u8], build: &Build, tag: u8) -> Result<Value> {
    let mut ctx = ctx.clone();
    let mut keys = Vec::new();
    for i in 0..6 {
        // Deterministic fixture keys. Never use with real assets.
        keys.push(SecretKey::from_byte_array(&[tag + i; 32])?);
    }
    let owners: Vec<_> = keys.iter().enumerate().map(|(i, k)| owner(i, k)).collect();
    let origin = packed::Byte32::from_slice(&[tag; 32])?;
    let marker = packed::Script::new_builder()
        .code_hash(origin.clone())
        .hash_type(ckb_types::core::ScriptHashType::Type)
        .args([tag; 32].as_slice().pack())
        .build();
    let ty = json!({"code_hash":hex0x(marker.calc_script_hash().as_slice()),"hash_type":"type","args":hex0x(origin.as_slice())});
    let deployment = json!({"tx_hash":hex0x(origin.as_slice())});
    let cell = packed::CellOutput::new_builder().capacity(200_000 * SHANNONS).build();
    ctx.create_cell_with_out_point(packed::OutPoint::new(origin.clone(), 0), cell.clone(), Bytes::copy_from_slice(auth));
    ctx.create_cell_with_out_point(
        packed::OutPoint::new(origin.clone(), 1),
        cell.as_builder().type_(Some(marker).pack()).build(),
        Bytes::copy_from_slice(&build.elf),
    );
    let funding = packed::CellOutput::new_builder().lock(script(&wallet(&owners[0]))?).capacity(UNIT).build();
    ctx.create_cell_with_out_point(packed::OutPoint::new(origin, 2), funding, Bytes::new());
    let order: [&[usize]; 5] = [&[1], &[1, 2], &[2, 5], &[5, 2, 3, 4], &[3, 4]];
    let mut parent = deployment.clone();
    let mut measurements = vec![];
    for (step, name) in STEPS.into_iter().enumerate() {
        let tx = unsigned(build, &deployment, &parent, &ty, step, &owners)?;
        let hash = digest(&tx, &script(&ty)?);
        let mut seals = Vec::new();
        for (&i, &n) in order[step].iter().zip(WIDTHS[step]) {
            let p = proof(if matches!(i, 2 | 4) { 7 } else { 0 }, hash, &keys[i])?;
            ensure!(p.len() == n as usize);
            seals.extend(p);
        }
        let wallet = |proof: Vec<u8>| -> Result<TransactionView> {
            let pending = replace(&tx, 1, proof)?;
            replace(&pending, 0, sign(message(&pending, 0)?, &keys[0]))
        };
        let signed = wallet(seals.clone())?;
        let cycles = ctx.verify_tx(&signed, MAX)?;
        let groups = groups::measure(&ctx, &signed, &ty, cycles, order[step].len())?;
        let mut controls = vec![];
        for exit in [47, 48] {
            let mut wrong = seals.clone();
            if exit == 47 {
                wrong.pop();
            } else {
                *wrong.last_mut().unwrap() ^= 1;
            }
            let bad = wallet(wrong)?;
            let reason = ctx.verify_tx(&bad, MAX).expect_err("accepted bad policy").to_string();
            let actual = reason
                .split_once("error code ")
                .context("missing VM exit")?
                .1
                .split_whitespace()
                .next()
                .context("no exit")?
                .parse::<i32>()?;
            ensure!(actual == exit && reason.contains(if step == 0 { "Outputs[0].Type" } else { "Inputs[0].Type" }), "{reason}");
            controls.push(json!({"exit":actual,"packed":sha256_hex(bad.data().as_slice())}));
        }
        measurements.push(json!({"name":name,"digest":hex0x(&hash),"packed":sha256_hex(signed.data().as_slice()),
            "bytes":signed.data().as_slice().len(),"cycles":cycles,"groups":groups,"controls":controls}));
        parent = json!({"tx_hash":hex0x(signed.hash().as_slice())});
        ctx.create_cell_with_out_point(
            packed::OutPoint::new(signed.hash(), 0),
            signed.outputs().get(0).unwrap(),
            signed.outputs_data().get(0).unwrap().raw_data(),
        );
    }
    Ok(json!(measurements))
}

pub(super) fn compare(ctx: &Vm, auth: &[u8], build: &Build, dir: &Path) -> Result<()> {
    let old = Build::compile(dir.join("old"), "control")?;
    let mut results = vec![];
    for tag in [0x31, 0x52] {
        let before = paired(ctx, auth, &old, tag)?;
        let after = paired(ctx, auth, build, tag)?;
        results.push(json!({"tag":tag,"before":before,"after":after}));
    }
    fs::write(dir.join("comparison.json"), serde_json::to_string_pretty(&results)? + "\n")?;
    Ok(())
}
