// SPDX-License-Identifier: MIT
//! Rebuild both complete deployments and account for the child VM separately.
use super::*;
use crate::placement::replay::cost_trace;
use ckb_testtool::ckb_script::ScriptGroupType;

fn costs(ctx: &Vm, row: &Value, programs: &[Value], translated: bool) -> Result<Value> {
    let tx = packed_tx(&row["tx"])?;
    let mut locks = vec![];
    let mut types = vec![];
    let mut capacity_in = 0u64;
    let mut capacity_out = 0u64;
    for cell in tx.raw().inputs().into_iter() {
        let (output, _) = ctx.get_cell(&cell.previous_output()).context("input")?;
        capacity_in += Unpack::<u64>::unpack(&output.capacity());
        if !locks.contains(&output.lock()) {
            locks.push(output.lock());
        }
        if let Some(ty) = output.type_().to_opt() {
            if !types.contains(&ty) {
                types.push(ty);
            }
        }
    }
    for output in tx.raw().outputs().into_iter() {
        capacity_out += Unpack::<u64>::unpack(&output.capacity());
        if let Some(ty) = output.type_().to_opt() {
            if !types.contains(&ty) {
                types.push(ty);
            }
        }
    }
    let mut groups = vec![];
    let mut total = 0;
    let mut instructions = 0;
    let mut ecalls = 0;
    for (kind, scripts) in [(ScriptGroupType::Lock, locks), (ScriptGroupType::Type, types)] {
        for script in scripts {
            let trace = cost_trace::measure(ctx, &tx.clone().into_view(), &script, kind, CEILING);
            ensure!(trace.status == "measured" && trace.exit_code == Some(0), "{:?}", trace.unavailable_reason);
            let cycles = trace.authoritative_cycles.context("group cycles")?;
            total += cycles;
            let spawned = translated && kind == ScriptGroupType::Lock;
            ensure!(trace.vms.len() == if spawned { 2 } else { 1 });
            let mut images = vec![];
            for (i, vm) in trace.vms.iter().enumerate() {
                let code =
                    programs.iter().find(|p| p["sha256"] == format!("0x{}", vm.program_sha256)).context("unbound ELF")?;
                if i == 0 {
                    ensure!(code["data_hash"] == hex0x(script.code_hash().as_slice()));
                } else {
                    ensure!(code["file"] == "target/transcript-auth");
                }
                let steps = vm.instructions.values().sum::<u64>();
                let calls = vm.syscalls.values().sum::<u64>();
                instructions += steps;
                ecalls += calls;
                let attributed = vm.pcs.values().map(|pc| pc.instruction_cycles + pc.synchronous_syscall_cycles).sum::<u64>();
                images.push(json!({"file":code["file"], "vm":vm.vm_id, "stack_bytes":vm.observed_stack_bytes,
                    "touched_guest_bytes":vm.touched_guest_page_bytes, "instructions":steps,
                    "ecalls":calls, "attributed_cycles":attributed}));
            }
            groups.push(json!({"role":format!("{kind:?}"),"script_hash":hex0x(script.calc_script_hash().as_slice()),
                "cycles":cycles,"scheduler_and_loading_cycles":trace.scheduler_and_loading_cycles,"images":images}));
        }
    }
    let recorded = if row["cycles"].is_null() { &row["result"]["cycles"] } else { &row["cycles"] };
    ensure!(total == u64::from_str_radix(recorded.as_str().context("cycles")?.trim_start_matches("0x"), 16)?);
    let payload = tx.witnesses().into_iter().map(|w| w.raw_data().len()).sum::<usize>();
    Ok(json!({"tx_hash":hex0x(tx.calc_tx_hash().as_slice()), "tx_bytes":tx.as_slice().len(),
        "witness_vector_bytes":tx.witnesses().as_slice().len(),"witness_payload_bytes":payload,
        "fee_shannons":capacity_in.checked_sub(capacity_out).context("capacity")?,
        "cycles":total,"instructions":instructions,"ecalls":ecalls,"groups":groups}))
}

fn replay_locks(mut saved: Value) -> Result<Value> {
    let (mut ctx, codes) = restore(&mut saved, &LOCK_FILES)?;
    let mut programs = vec![];
    for (i, path) in LOCK_FILES.iter().enumerate() {
        let bytes = decode_hex(saved["deployment"]["tx"]["outputs_data"][i].as_str().context("code")?)?.len();
        programs.push(json!({"file":path,"elf_bytes":bytes, "deployed_ckb":bytes+100,
            "sha256":saved["sha256"][i],"data_hash":codes[i]}));
    }
    let mut results = vec![];
    for (arm, translated) in [("original", false), ("cellscript", true)] {
        verify_leg(&mut ctx, &saved, &codes, translated)?;
        layout_controls(&ctx, &saved[arm])?;
        for step in ["mint", "rotate", "burn", "payment", "prefix", "settlement"] {
            let mut row = costs(&ctx, &saved[arm][step], &programs, translated).with_context(|| format!("{arm} {step}"))?;
            row["step"] = json!(step);
            row["arm"] = json!(arm);
            row["committed"] = json!(step != "prefix");
            results.push(row);
        }
    }
    Ok(json!({"programs":programs, "transactions":results}))
}

#[test]
#[ignore = "requires a fresh paired deployment"]
fn fresh_lock_chain() -> Result<()> {
    let dir = std::path::PathBuf::from(std::env::var("RUN_DIR")?);
    let results = replay_locks(serde_json::from_slice(&fs::read(dir.join("locks.json"))?)?)?;
    fs::write(dir.join("locks-groups.json"), serde_json::to_string_pretty(&results)? + "\n")?;
    Ok(())
}

#[test]
fn signed_locks() -> Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs");
    let mut prior = None;
    for name in ["locks", "locks-repeat"] {
        let saved: Value = serde_json::from_slice(&fs::read(dir.join(format!("{name}.json")))?)?;
        let id = saved["deployment"]["tx_hash"].as_str().context("deployment")?.to_owned();
        ensure!(prior.replace(id.clone()) != Some(id));
        let expected: Value = serde_json::from_slice(&fs::read(dir.join(format!("{name}-groups.json")))?)?;
        ensure!(replay_locks(saved)? == expected, "changed metrics for {name}");
    }
    Ok(())
}

// Evaluate one group at a time. The fixtures change only witnesses, leaving the
// transaction hash and the funded inputs intact. Some PoC fallbacks return 0.
fn layout_controls(ctx: &Vm, run: &Value) -> Result<()> {
    use crate::placement::replay::cost_measurement::{CycleObservation, measure_group};
    let check = |step: &str, label: &str, slots: Vec<Value>, expected: i8| -> Result<()> {
        let mut edited = run[step]["tx"].clone();
        edited["witnesses"] = json!(slots);
        let tx = packed_tx(&edited)?;
        let input = tx.raw().inputs().get(0).context("head")?;
        let lock = ctx.get_cell(&input.previous_output()).context("spent cell")?.0.lock();
        let result = measure_group(ctx, &tx.into_view(), &lock, ScriptGroupType::Lock, CEILING);
        let CycleObservation::Measured { exit_code, .. } = result.observation else {
            bail!("unmeasured {label}");
        };
        ensure!(exit_code == expected, "{step} {label}: got {exit_code}, expected {expected}");
        Ok(())
    };
    let ordinary = run["mint"]["tx"]["witnesses"].as_array().context("ordinary")?;
    let invalid = json!(hex0x(&layout(None, &[0; 65])));
    for (label, slot, new, exit) in [
        ("wrong seal", 0, invalid.clone(), 5),
        ("bad first table", 0, json!("0x01"), 0),
        ("no decoded message", 1, json!("0x01"), 5),
        ("second decoded message", 3, ordinary[1].clone(), 0),
        ("nonempty grouped witness", 2, json!("0xff"), 0),
    ] {
        let mut slots = ordinary.clone();
        slots[0] = invalid.clone();
        slots[slot] = new;
        check("mint", label, slots, exit)?;
    }
    let ordered = run["settlement"]["tx"]["witnesses"].as_array().context("ordered")?;
    let begin = ordered[0].clone();
    let first = ordered[1].clone();
    let second = ordered[2].clone();
    let blank = json!("0x");
    for (label, slots, exit) in [
        ("missing start", vec![blank.clone()], 8),
        ("start only", vec![begin.clone()], 8),
        ("late empty sequence", vec![blank.clone(), begin.clone()], 0),
        ("range before start", vec![first.clone(), begin.clone()], 7),
        ("duplicate start", vec![begin.clone(), first.clone(), begin.clone()], 7),
        ("gap", vec![begin.clone(), first.clone(), blank.clone(), second.clone()], 7),
        ("truncated last range", vec![begin.clone(), first.clone(), json!("0x030000ff")], 0),
    ] {
        check("settlement", label, slots, exit)?;
    }
    let encoded = decode_hex(first.as_str().context("segment")?)?;
    let signed = encoded.last_chunk::<65>().context("seal")?;
    let tx = packed_tx(&run["settlement"]["tx"])?;
    let input = tx.raw().inputs().get(0).context("order")?;
    let identity = ctx.get_cell(&input.previous_output()).context("order input")?.0.lock().calc_script_hash();
    let pair =
        |signature: &[u8]| table(&[identity.as_slice().to_vec(), [word(signature.len()), signature.to_vec()].concat()]);
    for (label, seals, exit) in [
        ("no seal", vec![], 5),
        ("incorrect seal", vec![pair(&[0; 65])], 5),
        ("second seal valid", vec![pair(&[0; 65]), pair(signed)], 0),
    ] {
        let items = table(&seals);
        let body = table(&[word(1), word(1), word(tx.raw().cell_deps().len()), word(0), message(&[])?, items]);
        let part = json!(hex0x(&[word(0xff000003), body].concat()));
        check("settlement", label, vec![begin.clone(), part, second.clone()], exit)?;
    }
    Ok(())
}
