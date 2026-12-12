// SPDX-License-Identifier: MIT
//! Rebuild the raw bodies, rehash the exact witnessed bytes and recover each owner.
use super::*;
use crate::placement::replay::{group, native_with_extra};
use crate::receipts::{CEILING, accept, insert, restore};
use ckb_testtool::{ckb_script::ScriptGroupType, context::Context as Vm};

fn authorization(ctx: &Vm, p: Profile, tx: &packed::Transaction, entry: &[u8], other: &[u8], stale: bool) -> Result<()> {
    if p == Native {
        let recovered = native_with_extra(ctx, tx, entry, Some(other));
        if stale {
            let error = recovered.expect_err("stale standard seal recovered");
            ensure!(error.to_string() == "signer mismatch", "{error}");
        } else {
            recovered?;
        }
    } else {
        verify::check_extras(ctx, tx, None, &[entry, other], stale.then_some(0))?;
    }
    Ok(())
}

fn controls(ctx: &Vm, row: &Value, plan: &Plan<'_>, mint: bool, entry: &[u8], codes: &[String]) -> Result<()> {
    let native = plan.profile == Native;
    let valid = &row["commit"]["tx"];
    let lock = if native { SECP } else { &codes[1] };
    let ty = &codes[plan.index + 2];
    let at = if mint { "Outputs[0].Type" } else { "Inputs[0].Type" };
    let cases = [
        ("stale tail", "Inputs[0].Lock", lock, if native { -31 } else { 5 }),
        ("signed different tail", at, ty, 5),
        ("signed oversized material", at, ty, 68),
        ("signed reversed fields", at, ty, if native { 25 } else { 5 }),
    ];
    let recorded = row["controls"].as_array().context("controls")?;
    ensure!(recorded.len() == cases.len());
    for (i, (control, (label, source, hash, exit))) in recorded.iter().zip(cases).enumerate() {
        let report = &control["result"];
        ensure!(report["status"] == "rejected" && report["label"] == label && report["matched_expected"] == true);
        ensure!(report["expected"] == json!({"source":source,"data_hash":hash,"error_code":exit}));
        let mut material = material();
        match i {
            0 | 1 => material[8192] ^= 1,
            2 => material.push(0),
            _ => {}
        }
        let (first, last) = if i == 3 { (material.as_slice(), entry) } else { (entry, material.as_slice()) };
        let mut candidate = valid.clone();
        candidate["witnesses"] =
            if native { json!([control["first"], hex0x(last)]) } else { json!([control["first"], hex0x(first), hex0x(last)]) };
        if i == 0 {
            ensure!(candidate == stale_tail(valid)?);
        }
        let tx = packed_tx(&candidate)?;
        authorization(ctx, plan.profile, &tx, first, last, i == 0)?;
        let error = ctx.verify_tx(&tx.into_view(), CEILING).expect_err("refusal accepted").to_string();
        for reason in [report["reason"].as_str().context("node refusal")?, &error] {
            ensure!(
                reason.contains(source) && reason.contains(&hash[2..]) && reason.contains(&format!("error code {exit} ")),
                "{reason}"
            );
        }
    }
    Ok(())
}

fn replay(mut saved: Value, paths: &[&str]) -> Result<Value> {
    let (mut ctx, codes) = restore(&mut saved, paths)?;
    let base = saved["cellbase"].as_str().context("base")?;
    let genesis = packed::Byte32::from_slice(&decode_hex(base)?)?;
    let secp = ckb_system_scripts::BUNDLED_CELL.get("specs/cells/secp256k1_blake160_sighash_all")?.into_owned();
    ensure!(ckb_hash_hex(&secp) == SECP);
    let secp_hash = sha256_hex(&secp);
    ctx.create_cell_with_out_point(packed::OutPoint::new(genesis, 1), packed::CellOutput::default(), Bytes::from(secp));
    let deployment = &saved["deployment"];
    let account = &deployment["tx"]["outputs"][PROGRAMS.len()]["lock"]["args"];
    ensure!(decode_hex(account.as_str().context("owner")?)?.len() == 20);
    let data = material();
    let digest = ckb_hash_hex(&data);
    let mut results = vec![];
    for index in 0..PROFILES.len() {
        let plan = Plan::new(deployment, base, &codes, index);
        let name = plan.profile.name();
        let native = plan.profile == Native;
        let owner = if native {
            json!({"code_hash":SECP,"hash_type":"data","args":account})
        } else {
            json!({"code_hash":codes[1],"hash_type":"data2","args":account})
        };
        ensure!(deployment["tx"]["outputs"][plan.source().1] == output(UNIT, &owner));
        ensure!(deployment["tx"]["outputs_data"][plan.source().1] == hex0x(b"seed"));
        let rows = &saved["stream"][name];
        for (step, mint) in [("mint", true), ("burn", false)] {
            let row = &rows[step];
            let committed = &row["commit"];
            let source = if mint { plan.source() } else { (&rows["mint"]["commit"], 0) };
            let mut expected = plan.body(source, mint)?;
            expected["witnesses"] = committed["tx"]["witnesses"].clone();
            ensure!(expected == committed["tx"]);
            let tx = packed_tx(&expected)?;
            let raw = tx.raw();
            ensure!(raw.inputs().len() == 1 && raw.outputs().len() == 1);
            let (input, prior) =
                ctx.get_cell(&raw.inputs().get(0).context("sole input")?.previous_output()).context("live input")?;
            let out = raw.outputs().get(0).context("output")?;
            ensure!(input.lock() == script(&owner)? && out.lock() == input.lock());
            ensure!(input.capacity() == out.capacity() && u64::from(out.capacity()) == UNIT);
            let (typed, plain) = if mint { (&out, &input) } else { (&input, &out) };
            ensure!(typed.type_().to_opt() == Some(script(&plan.ty)?) && plain.type_().to_opt().is_none());
            let output_data = raw.outputs_data().get(0).context("data")?.raw_data();
            ensure!(hex0x(if mint { &output_data } else { &prior }) == digest);
            let entry = sdk_payload(&plan.ty, mint, "stream")?;
            let transcript = if native {
                let hash = native_with_extra(&ctx, &tx, &entry, Some(&data))?;
                json!({"domain":"ckb-default-hash","digest":hex0x(&hash),"length_bytes":8,
                    "ordered_reads":["raw_tx_hash","witness[0].zeroed_lock","witness[1]"]})
            } else {
                let hash = verify::check_extras(&ctx, &tx, None, &[&entry, &data], None)?;
                json!({"domain":"ckb-tcob-sgohash","digest":hex0x(&hash),"length_bytes":4,
                    "ordered_reads":["raw_tx_hash","resolved[0].cell_output","resolved[0].data","witness[1]","witness[2]"]})
            };
            accept(&ctx, &tx, &committed["cycles"])?;
            controls(&ctx, row, &plan, mint, &entry, &codes)?;
            let lock_sha = if native { &secp_hash } else { saved["sha256"][1].as_str().context("lock ELF")? };
            let lock = group(&ctx, &tx, &owner, ScriptGroupType::Lock, lock_sha)?;
            let ty = group(&ctx, &tx, &plan.ty, ScriptGroupType::Type, saved["sha256"][index + 2].as_str().context("Type ELF")?)?;
            let cycles = lock["cycles"].as_u64().unwrap() + ty["cycles"].as_u64().unwrap();
            ensure!(committed["cycles"] == format!("0x{cycles:x}"));
            let elf = decode_hex(deployment["tx"]["outputs_data"][index + 2].as_str().context("Type")?)?.len();
            results.push(json!({"profile":name,"step":step,"tx_hash":committed["tx_hash"],"material_digest":digest,
                "transcript":transcript,"tx_bytes":tx.as_slice().len(),"witness_lengths":tx.witnesses().into_iter().map(|s|s.raw_data().len()).collect::<Vec<_>>(),
                "cycles":cycles,"type_elf_bytes":elf,"type_capacity_ckb":elf+100,"lock":lock,"type":ty,"refusals":4}));
            insert(&mut ctx, committed)?;
        }
    }
    Ok(json!(results))
}

#[test]
#[ignore = "requires a fresh local deployment"]
fn fresh() -> Result<()> {
    let path = std::env::var("RUN_DIR")?;
    let root = Path::new(&path);
    let (file, paths) =
        if root.join("stream-reviewed.json").exists() { ("stream-reviewed.json", &REVIEWED) } else { ("stream.json", &PROGRAMS) };
    let evidence = replay(serde_json::from_slice(&fs::read(root.join(file))?)?, paths)?;
    fs::write(root.join("stream-groups.json"), serde_json::to_string_pretty(&evidence)? + "\n")?;
    Ok(())
}

#[test]
fn archived() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs");
    let evidence = replay(serde_json::from_slice(&fs::read(root.join("stream.json"))?)?, &PROGRAMS)?;
    let expected: Value = serde_json::from_slice(&fs::read(root.join("stream-groups.json"))?)?;
    ensure!(evidence == expected);
    Ok(())
}

#[test]
#[ignore = "requires frozen compiler and SDK archives"]
fn reviewed() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/mixed-bundle/stream");
    let saved: Value = serde_json::from_slice(&fs::read(root.join("stream.json"))?)?;
    let evidence = replay(saved, &REVIEWED)?;
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/stream-reviewed-groups.json");
    fs::write(output, serde_json::to_string_pretty(&evidence)? + "\n")?;
    let expected: Value = serde_json::from_slice(&fs::read(root.join("stream-groups.json"))?)?;
    ensure!(evidence == expected);
    Ok(())
}

#[test]
fn altered_coverage_cannot_replay() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs");
    let saved: Value = serde_json::from_slice(&fs::read(root.join("stream.json"))?)?;
    let mut edited = saved.clone();
    let tx = &mut edited["stream"]["native"]["mint"]["commit"]["tx"];
    *tx = stale_tail(tx)?;
    ensure!(replay(edited, &PROGRAMS).unwrap_err().to_string() == "unexpected standard extra at witness 1");
    let mut reordered = saved;
    let slots = &mut reordered["stream"]["extra"]["mint"]["commit"]["tx"]["witnesses"];
    slots.as_array_mut().context("signed slots")?.swap(1, 2);
    ensure!(replay(reordered, &PROGRAMS).unwrap_err().to_string() == "unexpected Co-Build extra at witness 1");
    Ok(())
}
