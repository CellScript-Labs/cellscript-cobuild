// SPDX-License-Identifier: MIT
//! Check the signed shared slot, every group and each retained negative seal.
use super::*;
use crate::placement::replay::{group, native_with_extra};
use crate::receipts::{CEILING, accept, insert, restore};
use ckb_testtool::{ckb_script::ScriptGroupType, context::Context as Vm};

fn refused(
    ctx: &Vm,
    tx: packed::Transaction,
    report: &Value,
    label: &str,
    source: &str,
    hash: &str,
    exit: i64,
) -> Result<()> {
    ensure!(report["status"] == "rejected" && report["matched_expected"] == true && report["label"] == label);
    ensure!(report["expected"] == json!({"source":source,"data_hash":hash,"error_code":exit}));
    let message = ctx.verify_tx(&tx.into_view(), CEILING).expect_err("refusal accepted").to_string();
    for error in [report["reason"].as_str().context("reason")?, &message] {
        ensure!(
            error.contains(source) && error.contains(&hash[2..]) && error.contains(&format!("error code {exit} ")),
            "{error}"
        );
    }
    Ok(())
}

// Reconstruct every rejected transaction from the valid rotation. The
// wallet must sign this exact witness vector before any Type can reject it.
fn verify_overlap(ctx: &Vm, valid: &Value, saved: &Value, variant: &str, destination: &Path) -> Result<()> {
    let rows = &saved["policy"];
    let code = saved["code_hashes"][1].as_str().context("policy deployment")?;
    let [_, a, b, _] = groups(code);
    let tx = packed_tx(valid)?;
    let cases = overlaps(&a, &b, variant)?;
    let sample = &rows["overlap"];
    ensure!(sample["variant"] == variant);
    let records = sample["samples"].as_array().context("overlap samples")?;
    ensure!(records.len() == cases.len());
    let mut observations = vec![];
    for (case, record) in cases.iter().zip(records) {
        let mut body = valid.clone();
        body["witnesses"] = json!([record["first"]]);
        let candidate = packed_tx(&body)?;
        ensure!(candidate.raw().as_slice() == tx.raw().as_slice());
        native_with_extra(ctx, &candidate, &case.payload, None)?;
        let mut observed = json!({});
        for (i, (name, ty)) in [("burn", &a), ("mint", &b)].into_iter().enumerate() {
            let script = script(ty)?;
            let trace = crate::placement::replay::cost_trace::measure(
                ctx,
                &candidate.clone().into_view(),
                &script,
                ScriptGroupType::Type,
                CEILING,
            );
            ensure!(trace.status == "measured", "{:?}", trace.unavailable_reason);
            ensure!(trace.exit_code.map(i64::from) == Some(case.exits[i]));
            let [vm] = trace.vms.as_slice() else { bail!("expected one policy image") };
            ensure!(saved["sha256"][1] == format!("0x{}", vm.program_sha256));
            observed[name] = json!({"exit":trace.exit_code, "cycles":trace.authoritative_cycles.context("cycles")?,
                "script":hex0x(script.calc_script_hash().as_slice())});
        }
        let (at, exit) = case.expected();
        refused(ctx, candidate, &record["result"], case.name, at, code, exit)?;
        observations.push(json!({"case":case.name, "first":at, "exit":exit, "groups":observed}));
    }
    fs::write(destination, serde_json::to_string_pretty(&observations)? + "\n")?;
    Ok(())
}

fn verify(mut saved: Value, overlap: Option<(&str, &Path)>) -> Result<Value> {
    let (mut ctx, codes) = restore(&mut saved, &FILES)?;
    let base = saved["cellbase"].as_str().context("base")?;
    let genesis = packed::Byte32::from_slice(&decode_hex(base)?)?;
    let secp = ckb_system_scripts::BUNDLED_CELL.get("specs/cells/secp256k1_blake160_sighash_all")?.into_owned();
    ensure!(ckb_hash_hex(&secp) == SECP);
    let lock_sha = sha256_hex(&secp);
    ctx.create_cell_with_out_point(packed::OutPoint::new(genesis, 1), packed::CellOutput::default(), Bytes::from(secp));
    let deploy = &saved["deployment"];
    let owner = &deploy["tx"]["outputs"][FILES.len()]["lock"];
    ensure!(owner["hash_type"] == "data" && owner["code_hash"] == SECP);
    ensure!(deploy["tx"]["outputs"][FILES.len()] == output(UNIT, owner));
    ensure!(deploy["tx"]["outputs_data"][FILES.len()] == hex0x(b"seed"));
    let data = material();
    let rows = &saved["policy"];
    let types = groups(&codes[1]);
    let mut results = vec![];
    for (i, step) in STEPS.into_iter().enumerate() {
        let (a, b) = (&types[i], &types[i + 1]);
        let commit = &rows[step];
        let mut valid = body(deploy, base, source(deploy, rows, i), a, b)?;
        valid["witnesses"] = commit["tx"]["witnesses"].clone();
        ensure!(valid == commit["tx"]);
        let tx = packed_tx(&valid)?;
        let bytes = entry(a, b)?;
        let digest = native_with_extra(&ctx, &tx, &bytes, Some(&data))?;
        accept(&ctx, &tx, &commit["cycles"])?;
        if personalized() {
            let mut plan = blake2b_simd::Params::new();
            plan.hash_length(32).personal(b"cs-extra-demo-v1");
            ensure!(tx.as_slice().ends_with(&data));
            ensure!(hex0x(plan.hash(&data).as_bytes()) == commitment(&data));
            ensure!(rows["resigned"].is_object());
            if step == "rotate" {
                let record = &rows["resigned"];
                let mut candidate = stale_tail(&valid)?;
                candidate["witnesses"][0] = record["first"].clone();
                let rejected = packed_tx(&candidate)?;
                native_with_extra(&ctx, &rejected, &bytes, Some(&changed(&data)))?;
                let at = if script(a)?.calc_script_hash().as_slice() < script(b)?.calc_script_hash().as_slice() {
                    "Inputs[0].Type"
                } else {
                    "Outputs[0].Type"
                };
                refused(&ctx, rejected, &record["result"], "signed wrong material", at, &codes[1], 5)?;
            }
        }
        if step == "rotate" {
            let cases = controls(a, b)?;
            let controls_log = rows["controls"].as_array().context("controls")?;
            ensure!(controls_log.len() == cases.len());
            for ((name, at, exit, payload), record) in cases.into_iter().zip(controls_log) {
                let mut rejected = valid.clone();
                rejected["witnesses"][0] = record["first"].clone();
                let candidate = packed_tx(&rejected)?;
                native_with_extra(&ctx, &candidate, &payload, Some(&data))?;
                refused(&ctx, candidate, &record["result"], name, at, &codes[1], exit)?;
            }
            if let Some((variant, destination)) = overlap {
                verify_overlap(&ctx, &valid, &saved, variant, destination)?;
            }
            let stale = packed_tx(&stale_tail(&valid)?)?;
            let err = native_with_extra(&ctx, &stale, &bytes, Some(&changed(&data))).unwrap_err();
            ensure!(err.to_string() == "signer mismatch");
            refused(&ctx, stale, &rows["stale"], "stale material", "Inputs[0].Lock", SECP, -31)?;
        }
        let mut groups = json!({"lock":group(&ctx,&tx,owner,ScriptGroupType::Lock,&lock_sha)?});
        for (action, ty) in [("burn", a), ("mint", b)] {
            if !ty.is_null() {
                groups[action] = group(&ctx, &tx, ty, ScriptGroupType::Type, saved["sha256"][1].as_str().context("type")?)?;
            }
        }
        let cycles = groups.as_object().unwrap().values().map(|g| g["cycles"].as_u64().unwrap()).sum::<u64>();
        ensure!(commit["cycles"] == format!("0x{cycles:x}"));
        results.push(json!({"step":step,"tx_hash":commit["tx_hash"],"cycles":cycles,"groups":groups,
            "tx_bytes":tx.as_slice().len(),"witness_lengths":tx.witnesses().into_iter().map(|w|w.raw_data().len()).collect::<Vec<_>>(),
            "digest":hex0x(&digest),"material_digest":commitment(&data),"policy":hex0x(&bytes)}));
        insert(&mut ctx, commit)?;
    }
    Ok(json!(results))
}

#[test]
#[ignore = "requires generated policy SDK and ELF"]
fn reviewed() -> Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let archive = repo.join("research/mixed-bundle/policy");
    let root = std::env::var_os("POLICY_RUN").map(std::path::PathBuf::from).unwrap_or_else(|| archive.clone());
    let variant = std::env::var_os("POLICY_OVERLAP");
    let output = root.join("overlap.json");
    let overlap = variant.as_deref().map(|v| v.to_str().context("policy variant")).transpose()?;
    let evidence =
        verify(serde_json::from_slice(&fs::read(root.join("policy.json"))?)?, overlap.map(|v| (v, output.as_path())))?;
    if personalized() {
        let saved: Value = serde_json::from_slice(&fs::read(root.join("policy.json"))?)?;
        for step in STEPS {
            let tx = packed_tx(&saved["policy"][step]["tx"])?;
            fs::write(root.join(format!("{step}.packed")), tx.as_slice())?;
        }
    }
    if root == archive {
        let expected: Value = serde_json::from_slice(&fs::read(archive.join("groups.json"))?)?;
        ensure!(evidence == expected);
        let repeat = archive.join("repeat");
        let second = verify(serde_json::from_slice(&fs::read(repeat.join("policy.json"))?)?, None)?;
        let measured: Value = serde_json::from_slice(&fs::read(repeat.join("groups.json"))?)?;
        ensure!(second == measured);
        for i in 0..STEPS.len() {
            ensure!(second[i]["tx_hash"] != evidence[i]["tx_hash"]);
            ensure!(second[i]["groups"]["lock"]["script"] != evidence[i]["groups"]["lock"]["script"]);
            for key in ["policy", "material_digest", "witness_lengths"] {
                ensure!(second[i][key] == evidence[i][key]);
            }
            for action in ["mint", "burn"] {
                ensure!(second[i]["groups"][action] == evidence[i]["groups"][action]);
            }
        }
    } else {
        fs::write(root.join("groups.json"), serde_json::to_string_pretty(&evidence)? + "\n")?;
    }
    Ok(())
}
