// SPDX-License-Identifier: MIT
//! Check the signed shared slot, every group and each retained negative seal.
use super::*;
use crate::placement::replay::{group, native_with_extra};
use crate::receipts::{CEILING, accept, insert, restore};
use ckb_testtool::{ckb_script::ScriptGroupType, context::Context as Vm};

fn refused(ctx: &Vm, tx: packed::Transaction, report: &Value, label: &str, source: &str, hash: &str, exit: i64) -> Result<()> {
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

fn verify(mut saved: Value) -> Result<Value> {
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
        if step == "rotate" {
            let cases = controls(a, b)?;
            let saved = rows["controls"].as_array().context("controls")?;
            ensure!(saved.len() == cases.len());
            for ((name, at, exit, payload), record) in cases.into_iter().zip(saved) {
                let mut rejected = valid.clone();
                rejected["witnesses"][0] = record["first"].clone();
                let candidate = packed_tx(&rejected)?;
                native_with_extra(&ctx, &candidate, &payload, Some(&data))?;
                refused(&ctx, candidate, &record["result"], name, at, &codes[1], exit)?;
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
            "digest":hex0x(&digest),"material_digest":ckb_hash_hex(&data),"policy":hex0x(&bytes)}));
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
    let evidence = verify(serde_json::from_slice(&fs::read(root.join("policy.json"))?)?)?;
    if root == archive {
        let expected: Value = serde_json::from_slice(&fs::read(archive.join("groups.json"))?)?;
        ensure!(evidence == expected);
        let repeat = archive.join("repeat");
        let second = verify(serde_json::from_slice(&fs::read(repeat.join("policy.json"))?)?)?;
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
