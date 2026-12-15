//! Exact Script replay of both sides using their actual deployed code and outpoints.
#[path = "locks.rs"]
mod locks;
use super::*;
use crate::lifecycle::{EXTRA, FIRST, SECOND, dep, typed};
use ckb_testtool::context::Context as Vm;
use ckb_types::bytes::Bytes;

pub(crate) const CEILING: u64 = 100_000_000;
const BASE: &str = "0xf45444cf5da12e571a468cb521b52ba1e0b79adfb1ca7b42ab925b0c5dc6fc7e";
const GENESIS: &str = "0xb1308c5915db1ae2ed1511f83daf95224bbdef11e226d7054b5720b9efee90d5";

pub(crate) fn insert(ctx: &mut Vm, receipt: &Value) -> Result<()> {
    let tx = packed_tx(&receipt["tx"])?;
    ensure!(receipt["status"]["status"] == "committed");
    let hash = tx.calc_tx_hash();
    ensure!(receipt["tx_hash"] == hex0x(hash.as_slice()));
    let raw = tx.raw();
    for (i, output) in raw.outputs().into_iter().enumerate() {
        let out = packed::OutPoint::new(hash.clone(), i as u32);
        ensure!(ctx.get_cell(&out).is_none());
        ctx.create_cell_with_out_point(out, output, raw.outputs_data().get(i).context("cell data")?.raw_data());
    }
    Ok(())
}

pub(crate) fn accept(ctx: &Vm, tx: &packed::Transaction, cycles: &Value) -> Result<()> {
    let expected = u64::from_str_radix(cycles.as_str().context("missing cycles")?.trim_start_matches("0x"), 16)?;
    let measured = ctx.verify_tx(&tx.clone().into_view(), CEILING)?;
    ensure!(measured == expected, "observed {measured}, recorded {expected}");
    Ok(())
}

fn check_error(reason: &str, source: &str, code: &str) -> Result<()> {
    ensure!(
        reason.contains(source) && reason.contains("error code 5 ") && reason.contains(&code[2..]),
        "unexpected rejection: {reason}"
    );
    Ok(())
}

fn changed_seal(value: &Value, index: usize) -> Result<Value> {
    let mut result = value.clone();
    let mut w = decode_hex(value["witnesses"][index].as_str().context("witness")?)?;
    let at = w.len().checked_sub(65).context("short seal")?;
    w[at] ^= 1;
    result["witnesses"][index] = json!(hex0x(&w));
    Ok(result)
}

fn verify_controls(ctx: &Vm, run: &Value, one: &Value, two: &Value, lock: &str, otx: &str, ty: &str) -> Result<()> {
    let mint = &run["mint"]["tx"];
    let mut msg = message(&[(one, b"MINT")])?;
    let mut extra = EXTRA.to_vec();
    msg[32] ^= 1;
    extra[0] ^= 1;
    let mint_message = message(&[(one, b"MINT")])?;
    for (name, m, e) in [("resigned_message", &msg, EXTRA), ("resigned_extra", &mint_message, extra.as_slice())] {
        let row = &run[name];
        let p = packed_tx(&row["tx"])?;
        ensure!(p.raw().as_slice() == packed_tx(mint)?.raw().as_slice());
        verify::ordinary(ctx, &p, Some((1, m)), e)?;
        accept(ctx, &p, &row["result"]["cycles"])?;
    }
    let rejected = run["rejected"].as_array().context("controls")?;
    let specs = [
        ("first seal", "mint", "Inputs[0].Lock", lock),
        ("second seal", "mint", "Inputs[1].Lock", lock),
        ("signed message", "mint", "Inputs[0].Lock", lock),
        ("extra witness", "mint", "Inputs[0].Lock", lock),
        ("empty mint data", "mint", "Outputs[0].Type", ty),
        ("old action", "rotate", "Inputs[0].Type", ty),
        ("new action", "rotate", "Outputs[1].Type", ty),
        ("burn action", "burn", "Inputs[0].Type", ty),
        ("message-free extra witness", "payment", "Inputs[0].Lock", lock),
        ("first OTX output", "settlement", "Inputs[0].Lock", otx),
        ("second OTX output", "settlement", "Inputs[1].Lock", otx),
    ];
    ensure!(rejected.len() == specs.len());
    for (i, (label, step, source, hash)) in specs.into_iter().enumerate() {
        let row = &rejected[i];
        let proof = &row["result"];
        ensure!(proof["matched_expected"] == true && proof["status"] == "rejected" && proof["label"] == label);
        ensure!(proof["expected"] == json!({"source":source,"data_hash":hash,"error_code":5}));
        check_error(proof["reason"].as_str().context("reason")?, source, hash)?;
        let tx = &row["tx"];
        let p = packed_tx(tx)?;
        let mut expected = run[step]["tx"].clone();
        match i {
            0 | 1 => expected = changed_seal(&expected, i)?,
            2 | 3 => {
                let refresh = if i == 2 { "resigned_message" } else { "resigned_extra" };
                expected = run[refresh]["tx"].clone();
                expected["witnesses"][0] = mint["witnesses"][0].clone();
            }
            4..=7 => {
                let action = match i {
                    4 => {
                        expected["outputs_data"][0] = json!("0x");
                        (1, mint_message.clone())
                    }
                    5 => (0, message(&[(two, b"MINT"), (one, b"MINT")])?),
                    6 => (0, message(&[(two, b"BURN"), (one, b"BURN")])?),
                    _ => (0, message(&[(two, b"MINT")])?),
                };
                verify::ordinary(ctx, &p, Some((action.0, &action.1)), EXTRA)?;
                expected["witnesses"] = tx["witnesses"].clone();
            }
            8 => {
                verify::check_signers(ctx, &p, None, &extra, Some(0))?;
                expected["witnesses"][1] = tx["witnesses"][1].clone();
                expected["witnesses"][2] = json!(hex0x(&extra));
            }
            9 | 10 => expected["outputs_data"][i - 9] = json!(hex0x(b"other")),
            _ => unreachable!(),
        }
        ensure!(tx == &expected, "unexpected control {label}");
        let error = ctx.verify_tx(&p.into_view(), CEILING).expect_err("negative control passed");
        check_error(&error.to_string(), source, hash)?;
    }
    Ok(())
}

fn verify_leg(ctx: &mut Vm, saved: &Value, codes: &[String], translated: bool) -> Result<()> {
    let deploy = &saved["deployment"];
    let hash = committed_transaction_hash(deploy)?;
    let (run, index) = if translated { (&saved["cellscript"], 4) } else { (&saved["original"], 3) };
    let start = codes.len() + if translated { 3 } else { 0 };
    let native = translated && codes.len() == LOCK_FILES.len();
    let (lock_id, otx_id) = if native { (5, 6) } else { (1, 2) };
    let ty = &codes[index];
    let one = json!({"code_hash":ty,"hash_type":"data2","args":"0x01"});
    let two = json!({"code_hash":ty,"hash_type":"data2","args":"0x02"});
    let a = &deploy["tx"]["outputs"][start]["lock"];
    let b = &deploy["tx"]["outputs"][start + 1]["lock"];
    ensure!(a != b);
    for (i, l) in [a, b].into_iter().enumerate() {
        ensure!(l["args"] == deploy["tx"]["outputs"][codes.len() + i]["lock"]["args"]);
    }
    for (i, lock) in [a, b, a].into_iter().enumerate() {
        ensure!(deploy["tx"]["outputs"][start + i] == output(UNIT, lock));
        ensure!(lock["code_hash"] == codes[lock_id] && lock["hash_type"] == "data2");
        ensure!(deploy["tx"]["outputs_data"][start + i] == hex0x([b"a".as_slice(), b"b", b"more"][i]));
    }
    let to_otx = |l: &Value| json!({"code_hash":codes[otx_id],"hash_type":"data2","args":l["args"]});
    let mut bootstrap = vec![dep(hash, 0), dep(BASE, 3), dep(hash, lock_id as u64)];
    let mut ordered = vec![dep(hash, 0), dep(BASE, 3), dep(hash, otx_id as u64)];
    if native {
        bootstrap.push(dep(hash, 7));
        ordered.push(dep(hash, 7));
    }
    let mut ordinary = bootstrap.clone();
    ordinary.push(dep(hash, index as u64));
    let link = |from: &Value, i: usize| input(from, i as u64);
    let expected = [
        (
            "mint",
            transaction(
                &[link(deploy, start), link(deploy, start + 1), link(deploy, start + 2)],
                vec![typed(2 * UNIT, a, &one), output(UNIT, b)],
                vec![hex0x(FIRST), "0x".into()],
                ordinary.clone(),
                vec![],
                vec![],
            )?,
            Some((1, message(&[(&one, b"MINT")])?)),
        ),
        (
            "rotate",
            transaction(
                &[link(&run["mint"], 0), link(&run["mint"], 1)],
                vec![output(2 * UNIT, a), typed(UNIT, b, &two)],
                vec!["0x".into(), hex0x(SECOND)],
                ordinary.clone(),
                vec![],
                vec![],
            )?,
            Some((0, message(&[(&two, b"MINT"), (&one, b"BURN")])?)),
        ),
        (
            "burn",
            transaction(&[link(&run["rotate"], 1)], vec![output(UNIT, b)], vec![hex0x(b"change")], ordinary, vec![], vec![])?,
            Some((0, message(&[(&two, b"BURN")])?)),
        ),
        (
            "payment",
            transaction(
                &[link(&run["rotate"], 0), link(&run["burn"], 0)],
                vec![output(2 * UNIT, &to_otx(a)), output(UNIT, &to_otx(b))],
                vec![hex0x(b"left"), hex0x(b"right")],
                bootstrap,
                vec![],
                vec![],
            )?,
            None,
        ),
        (
            "settlement",
            transaction(
                &[link(&run["payment"], 0), link(&run["payment"], 1)],
                vec![output(2 * UNIT, a), output(UNIT, b)],
                vec![hex0x(b"settled A"), hex0x(b"settled B")],
                ordered,
                vec![],
                vec![],
            )?,
            None,
        ),
    ];
    for (name, mut body, msg) in expected {
        let record = &run[name];
        body["witnesses"] = record["tx"]["witnesses"].clone();
        ensure!(body == record["tx"], "unexpected {name} body");
        let tx = packed_tx(&body)?;
        if name == "settlement" {
            let digests = verify::ranges(ctx, &tx, 2)?;
            check_extension(ctx, &body, &run["prefix"], &digests)?;
        } else {
            verify::ordinary(ctx, &tx, msg.as_ref().map(|(i, m)| (*i, m.as_slice())), EXTRA)?;
        }
        accept(ctx, &tx, &record["cycles"]).with_context(|| format!("replay {name}"))?;
        insert(ctx, record)?;
    }
    verify_controls(ctx, run, &one, &two, &codes[lock_id], &codes[otx_id], ty)
}

// The segment at absolute slot 1 moves from extra to input-aligned. Its
// ordinal in the OTX stream and every byte of the signed segment stay fixed.
fn check_extension(ctx: &Vm, final_tx: &Value, prefix: &Value, digests: &[[u8; 32]]) -> Result<()> {
    let before = packed_tx(&prefix["tx"])?;
    let after = packed_tx(final_tx)?;
    let mut projected = final_tx.clone();
    for name in ["inputs", "outputs", "outputs_data", "witnesses"] {
        projected[name].as_array_mut().context("range list")?.pop().context("missing suffix")?;
    }
    ensure!(projected == prefix["tx"], "changed prefix or retained seal");
    ensure!(before.calc_tx_hash() != after.calc_tx_hash());
    // The prefix projection, OTX decoder and complete-byte hash have different contracts.
    let prior = before.witnesses().get(1).context("missing original segment")?.raw_data();
    let retained = after.witnesses().get(1).context("missing retained segment")?.raw_data();
    ensure!(prior.len() == 181 && prior.first_chunk::<32>().is_some());
    ensure!(prior.first_chunk::<32>() == retained.first_chunk::<32>());
    ensure!(ckb_hash(&prior) == ckb_hash(&retained));
    let first = verify::ranges(ctx, &before, 1)?;
    ensure!(first == digests[..1] && digests[0] != digests[1]);
    accept(ctx, &before, &prefix["result"]["cycles"])?;
    eprintln!(
        "OTX {} -> {}, retained digest {}, {} -> {} bytes",
        hex0x(before.calc_tx_hash().as_slice()),
        hex0x(after.calc_tx_hash().as_slice()),
        hex0x(&first[0]),
        before.as_slice().len(),
        after.as_slice().len()
    );
    // Change one covered value, framing byte or seal per trial.
    for edit in ["since", "data", "output", "deps", "count", "seal", "short"] {
        let mut changed = final_tx.clone();
        match edit {
            "since" => changed["inputs"][0]["since"] = json!("0x1"),
            "data" => changed["outputs_data"][0] = json!("0x01"),
            "output" => changed["outputs"][0]["capacity"] = json!("0x2e90edcfff"),
            "deps" => changed["cell_deps"].as_array_mut().unwrap().swap(0, 1),
            "short" => {
                let short = &prior[..31];
                ensure!(short.first_chunk::<32>().is_none());
                changed["witnesses"][1] = json!(hex0x(short));
            }
            "count" | "seal" => {
                let mut w = decode_hex(changed["witnesses"][1].as_str().unwrap())?;
                if edit == "count" {
                    w[32] ^= 1;
                } else {
                    *w.last_mut().unwrap() ^= 1;
                }
                ensure!(w.first_chunk::<32>() == prior.first_chunk::<32>());
                ensure!(ckb_hash(&w) != ckb_hash(&prior));
                changed["witnesses"][1] = json!(hex0x(&w));
            }
            _ => unreachable!(),
        }
        ensure!(verify::ranges(ctx, &packed_tx(&changed)?, 2).is_err(), "accepted {edit} change");
    }
    Ok(())
}

pub(crate) fn restore(saved: &mut Value, paths: &[&str]) -> Result<(Vm, Vec<String>)> {
    ensure!(
        saved["revision"] == include_str!("../ckb.rev").trim() && saved["cellbase"] == BASE && saved["genesis"] == GENESIS
    );
    ensure!(saved["ckb"].as_str().is_some_and(|v| v.starts_with("ckb 0.207.0 (f7fa443 ")));
    ensure!(decode_hex(saved["binary_sha256"].as_str().context("binary hash")?)?.len() == 32);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let files = load_programs(root, paths)?;
    let codes: Vec<_> = files.iter().map(|f| ckb_hash_hex(f)).collect();
    ensure!(
        saved["files"] == json!(paths)
            && saved["sha256"].as_array().is_some_and(|v| v.len() == files.len())
            && saved["code_hashes"] == json!(codes)
    );
    for (i, file) in files.iter().enumerate() {
        ensure!(saved["sha256"][i] == sha256_hex(file));
        let setup = &mut saved["deployment"]["tx"];
        ensure!(setup["outputs"][i] == output((file.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
        ensure!(setup["outputs_data"][i].is_null());
        setup["outputs_data"][i] = json!(hex0x(file));
    }
    let secp = fs::read(root.join(SECP_DATA))?;
    ensure!(saved["secp_data_sha256"] == sha256_hex(&secp));
    let mut ctx = Vm::new_with_deterministic_rng();
    let genesis = packed::Byte32::from_slice(&decode_hex(BASE)?)?;
    ctx.create_cell_with_out_point(packed::OutPoint::new(genesis, 3), packed::CellOutput::default(), Bytes::from(secp));
    insert(&mut ctx, &saved["deployment"])?;
    Ok((ctx, codes))
}

fn replay(mut saved: Value) -> Result<()> {
    for arm in ["original", "cellscript"] {
        ensure!(saved[arm]["prefix"].is_object(), "missing signed prefix for {arm}");
    }
    let (mut ctx, codes) = restore(&mut saved, &FILES)?;
    for translated in [false, true] {
        verify_leg(&mut ctx, &saved, &codes, translated)?;
    }
    Ok(())
}

#[test]
fn replay_signed_steps_and_controls() -> Result<()> {
    replay(serde_json::from_str(include_str!("../../docs/signed.json"))?)
}

#[test]
#[ignore = "requires receipts from scripts/node.sh"]
fn replay_fresh_chain() -> Result<()> {
    let file = Path::new(&std::env::var("RUN_DIR")?).join("signed.json");
    replay(serde_json::from_slice(&fs::read(file)?)?)
}

#[test]
fn signed_prefix_survives_otx_extension() -> Result<()> {
    let data: Value = serde_json::from_str(include_str!("../../docs/otx-staged.json"))?;
    let repeat: Value = serde_json::from_str(include_str!("../../docs/otx-repeat.json"))?;
    for arm in ["original", "cellscript"] {
        ensure!(data[arm]["settlement"]["tx_hash"] != repeat[arm]["settlement"]["tx_hash"]);
        ensure!(data[arm]["prefix"]["tx"]["witnesses"][1] != repeat[arm]["prefix"]["tx"]["witnesses"][1]);
    }
    replay(data.clone())?;
    replay(repeat)?;
    for arm in ["original", "cellscript"] {
        let mut incomplete = data.clone();
        incomplete[arm].as_object_mut().unwrap().remove("prefix");
        ensure!(replay(incomplete).unwrap_err().to_string() == format!("missing signed prefix for {arm}"));
    }
    let mut changed = data;
    changed["original"]["prefix"]["tx"]["witnesses"][1] = changed["cellscript"]["prefix"]["tx"]["witnesses"][1].clone();
    ensure!(replay(changed).is_err(), "accepted a different signed prefix");
    Ok(())
}

#[test]
fn evidence_changes_are_rejected() -> Result<()> {
    let saved: Value = serde_json::from_str(include_str!("../../docs/signed.json"))?;
    let mut swapped = saved.clone();
    let mint = &mut swapped["original"]["mint"]["tx"];
    let raw = packed_tx(mint)?.calc_tx_hash();
    mint["witnesses"].as_array_mut().unwrap().swap(0, 1);
    ensure!(packed_tx(mint)?.calc_tx_hash() == raw && replay(swapped).is_err());
    let mut changed = saved.clone();
    changed["cellscript"]["rejected"][5]["result"]["expected"]["error_code"] = json!(6);
    ensure!(replay(changed).is_err());
    let mut range = saved.clone();
    range["original"]["settlement"]["tx"]["witnesses"].as_array_mut().unwrap().swap(1, 2);
    ensure!(replay(range).is_err());
    let mut cost = saved;
    cost["original"]["mint"]["cycles"] = json!("0x1");
    ensure!(replay(cost).is_err());
    Ok(())
}
