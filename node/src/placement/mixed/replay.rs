// SPDX-License-Identifier: MIT
//! Rebuild the two distinct signer messages from actual resolved OutPoints.
use super::*;
use crate::placement::replay::group;
use crate::receipts::{CEILING, accept, insert, restore};
use ckb_testtool::{ckb_script::ScriptGroupType, context::Context as Vm};

fn raw(ctx: &Vm, tx: &packed::Transaction, index: usize, extra: &[u8]) -> Result<String> {
    let inputs = tx.raw().inputs();
    let wires = tx.witnesses();
    ensure!(wires.len() == inputs.len() + 1);
    let tail = wires.get(inputs.len()).context("extra")?;
    ensure!(tail.raw_data().as_ref() == extra);
    let mut h = blake2b_simd::Params::new().hash_length(32).personal(b"ckb-tcob-sgohash").to_state();
    h.update(tx.calc_tx_hash().as_slice());
    let mut owner = None;
    for (i, input) in inputs.into_iter().enumerate() {
        let (cell, data) = ctx.get_cell(&input.previous_output()).context("parent")?;
        h.update(cell.as_slice());
        h.update(data.pack().as_slice());
        if i == index {
            owner = Some(cell.lock());
        }
    }
    h.update(tail.as_slice());
    let digest = h.finalize();
    let w = wires.get(index).context("raw")?.raw_data();
    let seal = w.last_chunk::<65>().context("seal")?;
    ensure!(w.as_ref() == layout(None, seal));
    verify::recover(seal, digest.as_bytes(), &owner.context("owner")?)?;
    Ok(hex0x(digest.as_bytes()))
}

fn standard(ctx: &Vm, tx: &packed::Transaction, index: usize, action: &[u8]) -> Result<String> {
    ensure!(tx.raw().inputs().len() == 2 && tx.witnesses().len() == 3);
    let wire = tx.witnesses().get(index).context("entry")?.raw_data();
    let table = packed::WitnessArgs::from_slice(&wire)?;
    let seal = table.lock().to_opt().context("seal")?.raw_data();
    ensure!(wire.as_ref() == args(action, &seal));
    let blank = table.as_builder().lock(Some(Bytes::from(vec![0u8; 65])).pack()).build();
    let extra = tx.witnesses().get(2).unwrap().raw_data();
    ensure!(extra.as_ref() == action, "shared action differs from the native payload");
    let mut h = blake2b_simd::Params::new().hash_length(32).personal(b"ckb-default-hash").to_state();
    h.update(tx.calc_tx_hash().as_slice());
    for bytes in [blank.as_slice(), extra.as_ref()] {
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    }
    let digest = h.finalize();
    let input = tx.raw().inputs().get(index).context("standard input")?;
    let (cell, _) = ctx.get_cell(&input.previous_output()).context("parent")?;
    verify::recover(&seal, digest.as_bytes(), &cell.lock())?;
    Ok(hex0x(digest.as_bytes()))
}

fn with_signatures(mut body: Value, signed: &Value) -> Result<packed::Transaction> {
    body["witnesses"] = signed["witnesses"].clone();
    ensure!(body == *signed, "transaction differs from the planned roles");
    packed_tx(&body)
}

fn replay(mut report: Value) -> Result<Value> {
    ensure!(report["mixed"]["standard_alone"].is_object(), "missing single-owner transaction");
    let (mut ctx, codes) = restore(&mut report, &PROGRAMS)?;
    let base = report["cellbase"].as_str().context("genesis")?;
    let secp = ckb_system_scripts::BUNDLED_CELL.get("specs/cells/secp256k1_blake160_sighash_all")?.into_owned();
    ensure!(ckb_hash_hex(&secp) == SECP);
    let secp_hash = sha256_hex(&secp);
    ctx.create_cell_with_out_point(
        packed::OutPoint::new(packed::Byte32::from_slice(&decode_hex(base)?)?, 1),
        packed::CellOutput::default(),
        Bytes::from(secp),
    );
    let data = &report["mixed"];
    let deployment = &report["deployment"];
    let initial = &deployment["tx"]["outputs"][Extra.index()];
    let old = &initial["lock"];
    let wallet = &data["standard"];
    ensure!(old["code_hash"] == codes[1] && old["hash_type"] == "data2");
    ensure!(wallet["code_hash"] == SECP && wallet["hash_type"] == "data" && wallet["args"] != old["args"]);
    ensure!(*initial == output(UNIT, old) && deployment["tx"]["outputs_data"][Extra.index()] == hex0x(b"seed"));
    let plan = Plan { deployment, base, old: old.clone(), standard: wallet.clone(), ty: Native.target(&codes) };
    let issue = &data["issued"];
    let redeem = &data["redeemed"];
    let extra = output_entry(&payload(&plan.ty, true)?);
    let burn = payload(&plan.ty, false)?;
    let issue_body = plan.issue()?;
    ensure!(plan.positions(&[(deployment, Extra.index())], &issue_body)? == (0, 1));
    check_solo_predictions(&issue_body, &codes)?;
    let mint = with_signatures(issue_body, &issue["tx"])?;
    let m = raw(&ctx, &mint, 0, &extra)?;
    accept(&ctx, &mint, &issue["cycles"])?;
    insert(&mut ctx, issue)?;
    let order = [(issue, 1), (issue, 2)];
    let body = plan.redeem(&order)?;
    ensure!(plan.positions(&order, &body)? == (1, 0));
    let spend = with_signatures(body.clone(), &redeem["tx"])?;
    let a = raw(&ctx, &spend, 1, &burn)?;
    let b = standard(&ctx, &spend, 0, &burn)?;
    ensure!(a != b);
    accept(&ctx, &spend, &redeem["cycles"])?;
    insert(&mut ctx, redeem)?;

    let cases = data["rejected"].as_array().context("rejections")?;
    let ty = &codes[Native.code()];
    let specs = [
        ("edited mint extra", "Inputs[0].Lock", codes[1].as_str(), 5),
        ("stale raw seal", "Inputs[1].Lock", codes[1].as_str(), 5),
        ("stale standard seal", "Inputs[0].Lock", SECP, -31),
        ("both sign opposite operation", "Inputs[0].Type", ty.as_str(), 5),
        ("shared input collision", "Inputs[0].Type", ty.as_str(), 25),
        ("legacy receipt alone", "Inputs[0].Type", ty.as_str(), 25),
    ];
    ensure!(cases.len() == specs.len());
    let swapped = [order[1], order[0]];
    ensure!(plan.positions(&swapped, &plan.redeem(&order)?).is_err());
    let alternate = plan.redeem(&swapped)?;
    ensure!(plan.positions(&swapped, &alternate).is_err());
    let reversed = with_signatures(alternate, &cases[4]["tx"])?;
    let x = raw(&ctx, &reversed, 0, &burn)?;
    let y = standard(&ctx, &reversed, 1, &burn)?;
    ensure!(x != a && y != b && x != y);
    let opposite = with_signatures(body, &cases[3]["tx"])?;
    let wrong = payload(&plan.ty, true)?;
    raw(&ctx, &opposite, 1, &wrong)?;
    standard(&ctx, &opposite, 0, &wrong)?;
    ensure!(cases[0]["tx"] == stale(&issue["tx"], Extra)?);
    for (case, index) in [(1, 1), (2, 0)] {
        let mut expected = redeem["tx"].clone();
        expected["witnesses"][index] = cases[3]["tx"]["witnesses"][index].clone();
        ensure!(expected == cases[case]["tx"]);
    }
    for (case, (label, at, code, exit)) in cases.iter().zip(specs) {
        let receipt = &case["result"];
        ensure!(receipt["label"] == label && receipt["status"] == "rejected" && receipt["matched_expected"] == true);
        ensure!(receipt["expected"] == json!({"source":at,"data_hash":code,"error_code":exit}));
        let err = ctx.verify_tx(&packed_tx(&case["tx"])?.into_view(), CEILING).expect_err("unexpected acceptance").to_string();
        for reason in [receipt["reason"].as_str().context("reason")?, &err] {
            ensure!(reason.contains(at) && reason.contains(&code[2..]) && reason.contains(&format!("error code {exit} ")));
        }
    }
    let mut steps = vec![];
    for (step, tx, receipt) in [("mint", &mint, issue), ("burn", &spend, redeem)] {
        let mut traces = vec![
            group(&ctx, tx, old, ScriptGroupType::Lock, report["sha256"][1].as_str().context("old ELF")?)?,
            group(&ctx, tx, &plan.ty, ScriptGroupType::Type, report["sha256"][Native.code()].as_str().context("Type ELF")?)?,
        ];
        if step == "burn" {
            traces.push(group(&ctx, tx, wallet, ScriptGroupType::Lock, &secp_hash)?);
        }
        let cycles = traces.iter().map(|g| g["cycles"].as_u64().unwrap()).sum::<u64>();
        ensure!(receipt["cycles"] == format!("0x{cycles:x}"));
        steps.push(json!({"step":step,"tx_hash":receipt["tx_hash"],"tx_bytes":tx.as_slice().len(),"cycles":cycles,
            "witness_lengths":tx.witnesses().into_iter().map(|s|s.raw_data().len()).collect::<Vec<_>>(),
            "old_lock":traces[0],"native_type":traces[1],"standard_lock":traces.get(2)}));
    }
    let mut ledger = json!({"steps":steps,"rejections":cases.len(),"signing_digests":{"mint":m,
        "burn":{"legacy":a,"standard":b},"reversed":{"legacy":x,"standard":y}}});
    {
        let solo = &data["standard_alone"];
        let one = with_signatures(plan.solo(issue, 1)?, &solo["tx"])?;
        crate::placement::replay::native(&ctx, &one, &burn)?;
        accept(&ctx, &one, &solo["cycles"])?;
        let other = plan.solo(issue, 2)?;
        let err = preflight(&other, (issue, 2), &codes, false).err().context("missed solo conflict")?;
        ensure!(err.to_string().starts_with("Witness[0] conflict:"));
        let two = with_signatures(other, &cases[5]["tx"])?;
        let digest = raw(&ctx, &two, 0, &output_entry(&burn))?;
        ledger["solo_dry_runs"] = json!({
            "standard":{"tx_bytes":one.as_slice().len(),"cycles":solo["cycles"],"exit":0},
            "legacy":{"tx_bytes":two.as_slice().len(),"digest":digest,"failed_group":"Inputs[0].Type","exit":25}
        });
    }
    Ok(ledger)
}

#[test]
#[ignore = "requires a new two-owner devnet"]
fn fresh() -> Result<()> {
    let path = std::env::var("RUN_DIR")?;
    let dir = Path::new(&path);
    let records = replay(serde_json::from_slice(&fs::read(dir.join("mixed.json"))?)?)?;
    fs::write(dir.join("mixed-groups.json"), serde_json::to_string_pretty(&records)? + "\n")?;
    Ok(())
}

#[test]
fn shared_input() -> Result<()> {
    let mut report: Value = serde_json::from_str(include_str!("../../../../docs/mixed.json"))?;
    let observed = replay(report.clone())?;
    report["mixed"].as_object_mut().unwrap().remove("standard_alone");
    ensure!(replay(report).unwrap_err().to_string() == "missing single-owner transaction");
    let expected: Value = serde_json::from_str(include_str!("../../../../docs/mixed-groups.json"))?;
    ensure!(observed == expected);
    Ok(())
}

#[test]
fn each_receipt_as_the_only_input() -> Result<()> {
    let first: Value = serde_json::from_str(include_str!("../../../../docs/mixed-solo.json"))?;
    let second: Value = serde_json::from_str(include_str!("../../../../docs/mixed-solo-repeat.json"))?;
    ensure!(first["deployment"]["tx_hash"] != second["deployment"]["tx_hash"]);
    ensure!(first["code_hashes"] == second["code_hashes"]);
    for index in [1, 2] {
        ensure!(first["mixed"]["issued"]["tx"]["outputs"][index]["lock"] != second["mixed"]["issued"]["tx"]["outputs"][index]["lock"]);
    }
    for (report, ledger) in [
        (first, include_str!("../../../../docs/mixed-solo-groups.json")),
        (second, include_str!("../../../../docs/mixed-solo-repeat-groups.json")),
    ] {
        ensure!(replay(report)? == serde_json::from_str::<Value>(ledger)?, "solo observations changed");
    }
    Ok(())
}
