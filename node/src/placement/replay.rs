// SPDX-License-Identifier: MIT
//! Resolve every live input and verify the actual Lock and Type, including the failed pairing.
use super::*;
use crate::receipts::{CEILING, accept, insert, restore};
use ckb_testtool::{ckb_script::ScriptGroupType, context::Context as Vm};
#[allow(dead_code)]
#[path = "../../../.deps/cellscript/tests/support/cost_measurement.rs"]
pub(crate) mod cost_measurement;
#[path = "../../../.deps/cellscript/tests/support/cost_trace.rs"]
pub(crate) mod cost_trace;

pub(super) fn native(ctx: &Vm, tx: &packed::Transaction, bytes: &[u8]) -> Result<()> {
    native_with_extra(ctx, tx, bytes, None).map(drop)
}

pub(super) fn native_with_extra(ctx: &Vm, tx: &packed::Transaction, bytes: &[u8], extra: Option<&[u8]>) -> Result<[u8; 32]> {
    ensure!(tx.witnesses().len() == 1 + usize::from(extra.is_some()));
    let w = tx.witnesses().get(0).context("entry")?.raw_data();
    let table = packed::WitnessArgs::from_slice(&w)?;
    let seal = table.lock().to_opt().context("lock")?.raw_data();
    ensure!(w.as_ref() == args(bytes, &seal));
    let zero = table.as_builder().lock(Some(Bytes::from(vec![0u8; 65])).pack()).build();
    let mut h = blake2b_simd::Params::new().hash_length(32).personal(b"ckb-default-hash").to_state();
    h.update(tx.calc_tx_hash().as_slice());
    h.update(&(zero.as_slice().len() as u64).to_le_bytes());
    h.update(zero.as_slice());
    if let Some(expected) = extra {
        let material = tx.witnesses().get(1).context("material")?.raw_data();
        ensure!(material.as_ref() == expected, "unexpected standard extra at witness 1");
        h.update(&(material.len() as u64).to_le_bytes());
        h.update(&material);
    }
    let point = tx.raw().inputs().get(0).context("input")?.previous_output();
    let (cell, _) = ctx.get_cell(&point).context("parent")?;
    let digest = h.finalize();
    verify::recover(&seal, digest.as_bytes(), &cell.lock())?;
    Ok(digest.as_bytes().try_into()?)
}

fn authorization(ctx: &Vm, tx: &packed::Transaction, p: Profile, target: &Value, mint: bool, bad_scope: bool) -> Result<()> {
    if matches!(p, Original | Custom) {
        let msg = message(&[(target, if mint { b"MINT" } else { b"BURN" })])?;
        return verify::ordinary(ctx, tx, Some((0, &msg)), lifecycle::EXTRA);
    }
    let id = script(target)?.calc_script_hash();
    let mut bytes = [b"CSARGv1\0".as_slice(), id.as_slice(), &u32::to_le_bytes(if mint { 1 } else { 2 })].concat();
    if bad_scope {
        bytes[8] ^= 1
    }
    if p == Native { native(ctx, tx, &bytes) } else { verify::ordinary(ctx, tx, None, &bytes) }
}

pub(super) fn group(
    ctx: &Vm,
    tx: &packed::Transaction,
    script_value: &Value,
    role: ScriptGroupType,
    expected: &str,
) -> Result<Value> {
    let script = script(script_value)?;
    let trace = cost_trace::measure(ctx, &tx.clone().into_view(), &script, role, CEILING);
    ensure!(trace.status == "measured" && trace.exit_code == Some(0), "{:?}", trace.unavailable_reason);
    let [vm] = trace.vms.as_slice() else { bail!("expected one VM image") };
    ensure!(expected == format!("0x{}", vm.program_sha256));
    Ok(json!({"script":hex0x(script.calc_script_hash().as_slice()),"elf_sha256":expected,
      "cycles":trace.authoritative_cycles.context("cycles")?,"instructions":vm.instructions.values().sum::<u64>(),
      "syscalls":vm.syscalls,"stack_bytes":vm.observed_stack_bytes,"touched_guest_bytes":vm.touched_guest_page_bytes}))
}

fn check_rejects(ctx: &Vm, row: &Value, p: Profile, codes: &[String], mint: bool) -> Result<()> {
    let at = if mint { "Outputs[0].Type" } else { "Inputs[0].Type" };
    let ty = &codes[p.code()];
    let (lock, exit) = if p == Native { (SECP, -31) } else { (codes[1].as_str(), 5) };
    let mut specs = vec![("opposite action", at, ty.as_str(), 5), ("stale signature", "Inputs[0].Lock", lock, exit)];
    if matches!(p, Native | Extra) {
        specs.push(("different Type", at, ty, 5));
    }
    if mint && p == Extra {
        specs.push(("raw seal occupies native entry slot", at, &codes[Native.code()], 25));
    }
    let recorded = row["rejected"].as_array().context("negative cases")?;
    ensure!(recorded.len() == specs.len());
    for (i, (record, (label, source, code, expected))) in recorded.iter().zip(specs).enumerate() {
        let receipt = &record["result"];
        ensure!(receipt["label"] == label && receipt["status"] == "rejected" && receipt["matched_expected"] == true);
        ensure!(receipt["expected"] == json!({"source":source,"data_hash":code,"error_code":expected}));
        let mut candidate = row["commit"]["tx"].clone();
        let tx = packed_tx(&record["tx"])?;
        if i == 1 {
            candidate = stale(&candidate, p)?;
        } else {
            let target = if i == 3 {
                candidate["outputs"][0]["type"] = Native.target(codes);
                candidate["cell_deps"][3]["out_point"]["index"] = json!(format!("0x{:x}", Native.code()));
                Native.target(codes)
            } else {
                p.target(codes)
            };
            candidate["witnesses"] = record["tx"]["witnesses"].clone();
            authorization(ctx, &tx, p, &target, if i == 0 { !mint } else { mint }, i == 2)?;
        }
        ensure!(candidate == record["tx"], "unexpected negative case {label}");
        let error = ctx.verify_tx(&tx.into_view(), CEILING).expect_err("rejection accepted").to_string();
        for text in [receipt["reason"].as_str().context("node result")?, &error] {
            ensure!(
                text.contains(source) && text.contains(&code[2..]) && text.contains(&format!("error code {expected} ")),
                "{text}"
            );
        }
    }
    Ok(())
}

fn replay(saved: Value) -> Result<Value> {
    replay_with(saved, &PROGRAMS)
}

fn replay_with(mut saved: Value, paths: &[&str]) -> Result<Value> {
    let (mut ctx, codes) = restore(&mut saved, paths)?;
    let base = saved["cellbase"].as_str().context("base")?;
    let secp = ckb_system_scripts::BUNDLED_CELL.get("specs/cells/secp256k1_blake160_sighash_all")?.into_owned();
    ensure!(ckb_hash_hex(&secp) == SECP);
    let secp_hash = sha256_hex(&secp);
    let genesis = packed::Byte32::from_slice(&decode_hex(base)?)?;
    ctx.create_cell_with_out_point(packed::OutPoint::new(genesis, 1), packed::CellOutput::default(), Bytes::from(secp));
    let deploy = &saved["deployment"];
    let account = &deploy["tx"]["outputs"][Original.index()]["lock"]["args"];
    ensure!(decode_hex(account.as_str().context("owner args")?)?.len() == 20);
    let mut results = vec![];
    for p in PROFILES {
        let owner = if p == Native {
            json!({"code_hash":SECP,"hash_type":"data","args":account})
        } else {
            json!({"code_hash":codes[1],"hash_type":"data2","args":account})
        };
        ensure!(deploy["tx"]["outputs"][p.index()] == output(UNIT, &owner));
        ensure!(deploy["tx"]["outputs_data"][p.index()] == hex0x(b"seed"));
        let target = p.target(&codes);
        let data = &saved[p.name()];
        for (step, mint) in [("mint", true), ("burn", false)] {
            let row = &data[step];
            let receipt = &row["commit"];
            let src = if mint { (deploy, p.index()) } else { (&data["mint"]["commit"], 0) };
            let mut expected = body(deploy, base, &codes, p, src, mint)?;
            ensure!(preflight(&expected, src, &codes, mint)? == p);
            expected["witnesses"] = receipt["tx"]["witnesses"].clone();
            ensure!(expected == receipt["tx"]);
            let tx = packed_tx(&expected)?;
            let parent = tx.raw().inputs().get(0).context("singleton input")?.previous_output();
            let (before, prior) = ctx.get_cell(&parent).context("resolved input")?;
            let after = tx.raw().outputs().get(0).context("singleton output")?;
            ensure!(before.capacity() == after.capacity() && u64::from(after.capacity()) == UNIT);
            ensure!(before.lock() == after.lock() && before.lock() == script(&owner)?);
            ensure!(before.type_().to_opt() == if mint { None } else { Some(script(&target)?) });
            ensure!(after.type_().to_opt() == if mint { Some(script(&target)?) } else { None });
            ensure!(prior.as_ref() == if mint { b"seed".as_slice() } else { DATA });
            ensure!(tx.raw().outputs_data().get(0).unwrap().raw_data().as_ref() == if mint { DATA } else { b"spent" });
            if matches!(p, Native | Extra) {
                let encoded = payload(&target, mint)?;
                let slot = tx.witnesses().get(usize::from(p == Extra)).context("placement")?.raw_data();
                if p == Native {
                    let table = packed::WitnessArgs::from_slice(&slot)?;
                    ensure!(table.input_type().to_opt().context("entry field")?.raw_data().as_ref() == encoded);
                } else {
                    ensure!(slot.as_ref() == encoded);
                }
            }
            authorization(&ctx, &tx, p, &target, mint, false)?;
            accept(&ctx, &tx, &receipt["cycles"])?;
            check_rejects(&ctx, row, p, &codes, mint)?;
            let lock_sha = if p == Native { &secp_hash } else { saved["sha256"][1].as_str().context("lock ELF")? };
            let lock = group(&ctx, &tx, &owner, ScriptGroupType::Lock, lock_sha)?;
            let ty = group(&ctx, &tx, &target, ScriptGroupType::Type, saved["sha256"][p.code()].as_str().context("Type ELF")?)?;
            let cycles = lock["cycles"].as_u64().unwrap() + ty["cycles"].as_u64().unwrap();
            ensure!(receipt["cycles"] == format!("0x{cycles:x}"));
            let elf = decode_hex(deploy["tx"]["outputs_data"][p.code()].as_str().context("Type")?)?.len();
            results.push(json!({"profile":p.name(),"step":step,"tx_hash":receipt["tx_hash"],"capacity_shannons":UNIT,
                "tx_bytes":tx.as_slice().len(),"witness_lengths":tx.witnesses().into_iter().map(|s|s.raw_data().len()).collect::<Vec<_>>(),
                "cycles":cycles,"type_elf_bytes":elf,"lock":lock,"type":ty,"refusals":row["rejected"].as_array().unwrap().len()}));
            insert(&mut ctx, receipt)?;
        }
    }
    Ok(json!(results))
}

#[test]
#[ignore = "requires a fresh isolated placement deployment"]
fn fresh() -> Result<()> {
    let dir = std::env::var("RUN_DIR")?;
    let out = replay(serde_json::from_slice(&fs::read(Path::new(&dir).join("placement.json"))?)?)?;
    fs::write(Path::new(&dir).join("placement-groups.json"), serde_json::to_string_pretty(&out)? + "\n")?;
    Ok(())
}

#[test]
fn reject_incompatible_slot_before_signing() -> Result<()> {
    let data: Value = serde_json::from_str(include_str!("../../../docs/placement.json"))?;
    let codes: Vec<String> = serde_json::from_value(data["code_hashes"].clone())?;
    let mut unsigned = data["extra"]["mint"]["rejected"][3]["tx"].clone();
    let src = (&data["deployment"], Extra.index());
    unsigned["witnesses"] = json!([]);
    let err = preflight(&unsigned, src, &codes, true).err().context("accepted collision")?.to_string();
    for part in ["Witness[0]", "raw seal", "GroupOutput[0]", "WitnessArgs.input_type"] {
        ensure!(err.contains(part), "{err}");
    }
    unsigned["outputs"][0]["type"] = Extra.target(&codes);
    ensure!(preflight(&unsigned, src, &codes, true)? == Extra);
    unsigned["witnesses"] = json!(["0x"]);
    ensure!(preflight(&unsigned, src, &codes, true).is_err());
    Ok(())
}

#[test]
fn native_and_external_witnesses() -> Result<()> {
    let data: Value = serde_json::from_str(include_str!("../../../docs/placement.json"))?;
    let expected: Value = serde_json::from_str(include_str!("../../../docs/placement-groups.json"))?;
    let observed = replay(data)?;
    ensure!(observed == expected, "placement observations changed");
    let repeat = replay(serde_json::from_str(include_str!("../../../docs/placement-repeat.json"))?)?;
    let reference: Value = serde_json::from_str(include_str!("../../../docs/placement-repeat-groups.json"))?;
    ensure!(repeat == reference);
    for (a, b) in observed.as_array().unwrap().iter().zip(repeat.as_array().unwrap()) {
        ensure!(a["tx_hash"] != b["tx_hash"] && a["lock"]["script"] != b["lock"]["script"]);
        for field in ["profile", "step", "capacity_shannons", "tx_bytes", "witness_lengths", "type", "refusals"] {
            ensure!(a[field] == b[field], "deployment-dependent {field}");
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires the pinned development reader artifacts"]
fn readers() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let path = std::env::var_os("READER_RUN").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("research/mixed-bundle"));
    let out = replay_with(serde_json::from_slice(&fs::read(path.join("readers.json"))?)?, &READERS)?;
    fs::write(root.join("target/mixed-review/readers-groups.json"), serde_json::to_string_pretty(&out)? + "\n")?;
    Ok(())
}
