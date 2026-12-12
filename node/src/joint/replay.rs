//! Recreate the actual deployed context and measure each committed Script group.
use super::*;
use crate::receipts::{CEILING, accept, insert, restore};
use ckb_testtool::{ckb_script::ScriptGroupType, context::Context as Vm};

#[allow(dead_code)]
#[path = "../../../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[path = "../../../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;

fn measure(
    ctx: &Vm,
    tx: &packed::Transaction,
    record: &Value,
    plan: &Plan,
    step: Step,
    saved: &Value,
    arm: Arm,
) -> Result<Value> {
    let view = tx.clone().into_view();
    let mut groups = vec![];
    let mut sum = 0;
    let mut observe = |name: &str, ty: &Value, role: ScriptGroupType, program: usize| -> Result<()> {
        let s = script(ty)?;
        let trace = cost_trace::measure(ctx, &view, &s, role, CEILING);
        ensure!(trace.status == "measured" && trace.exit_code == Some(0), "{name} {:?}", trace.unavailable_reason);
        let cycles = trace.authoritative_cycles.context("cycles")?;
        sum += cycles;
        // The original Lock dynamically links auth in this VM.
        let [vm] = trace.vms.as_slice() else { bail!("expected one VM for {name}") };
        ensure!(saved["sha256"][program] == format!("0x{}", vm.program_sha256));
        groups.push(json!({"role":name,"script":hex0x(s.calc_script_hash().as_slice()),"cycles":cycles,
            "file":PROGRAMS[program],"sha256":vm.program_sha256,"stack_bytes":vm.observed_stack_bytes,
            "touched_bytes":vm.touched_guest_page_bytes}));
        Ok(())
    };
    observe("alice", &plan.alice, ScriptGroupType::Lock, 1)?;
    observe("bob", &plan.bob, ScriptGroupType::Lock, 1)?;
    if step != Step::Burn {
        observe("first", &plan.first, ScriptGroupType::Type, arm.demo)?;
    }
    if step != Step::Mint {
        observe("second", &plan.second, ScriptGroupType::Type, arm.demo)?;
    }
    observe("spore", &plan.token, ScriptGroupType::Type, arm.token)?;
    ensure!(record["cycles"] == format!("0x{sum:x}"), "group cycles disagree with node");
    Ok(json!({"arm":arm.name,"step":step.name(),"tx_hash":record["tx_hash"],"tx_bytes":tx.as_slice().len(),
        "cycles":sum,"witness_lengths":tx.witnesses().into_iter().map(|b|b.raw_data().len()).collect::<Vec<_>>(),"groups":groups}))
}

fn check(
    ctx: &Vm,
    body: &Value,
    actual: &Value,
    plan: &Plan,
    step: Step,
    change: Change,
    stale: Option<usize>,
) -> Result<packed::Transaction> {
    let mut expected = body.clone();
    expected["witnesses"] = actual["witnesses"].clone();
    ensure!(expected == *actual, "unexpected raw transaction");
    let tx = packed_tx(actual)?;
    let (msg, extra) = plan.messages(step, change)?;
    verify::check_signers(ctx, &tx, Some((1, &msg)), &extra, stale)?;
    Ok(tx)
}

fn verify_step(
    ctx: &Vm,
    body: &Value,
    row: &Value,
    plan: &Plan,
    step: Step,
    arm: Arm,
    codes: &[String],
) -> Result<packed::Transaction> {
    let valid = &row["commit"];
    let (msg, extra) = plan.messages(step, Change::None)?;
    review_signed(&valid["tx"], &msg, &extra)?;
    let committed = check(ctx, body, &valid["tx"], plan, step, Change::None, None)?;
    accept(ctx, &committed, &valid["cycles"])?;
    let refresh = &row["resigned"];
    let positive = check(ctx, body, &refresh["tx"], plan, step, Change::Info, None)?;
    accept(ctx, &positive, &refresh["result"]["cycles"])?;
    let rejects = row["rejected"].as_array().context("rejected")?;
    let cases = controls(codes, arm, step);
    ensure!(rejects.len() == cases.len());
    for (record, case) in rejects.iter().zip(cases) {
        let tx = check(ctx, body, &record["tx"], plan, step, case.change, case.stale)?;
        if let Some(i) = case.stale {
            let mut expected = refresh["tx"].clone();
            expected["witnesses"][i] = valid["tx"]["witnesses"][i].clone();
            ensure!(record["tx"] == expected, "expected exactly one stale seal");
        }
        let result = &record["result"];
        ensure!(result["matched_expected"] == true && result["status"] == "rejected" && result["label"] == case.label);
        ensure!(result["expected"] == json!({"data_hash":case.code,"source":case.source,"error_code":case.exit}));
        let error = ctx.verify_tx(&tx.into_view(), CEILING).expect_err("negative control passed");
        for reason in [result["reason"].as_str().context("node error")?, &error.to_string()] {
            ensure!(
                reason.contains(case.source)
                    && reason.contains(&case.code[2..])
                    && reason.contains(&format!("error code {} ", case.exit)),
                "unexpected {reason}"
            );
        }
    }
    Ok(committed)
}

fn replay(mut data: Value) -> Result<Value> {
    let (mut ctx, codes) = restore(&mut data, &PROGRAMS)?;
    let deploy = &data["deployment"];
    let base = data["cellbase"].as_str().context("base")?;
    let mut results = vec![];
    for arm in ARMS {
        let plan = Plan::new(deploy, base, &codes, arm)?;
        let mut prev = deploy;
        for step in Step::ALL {
            let row = &data[arm.name][step.name()];
            let body = plan.body(step, &step.sources(prev, arm))?;
            let tx = verify_step(&ctx, &body, row, &plan, step, arm, &codes)?;
            let committed = &row["commit"];
            results.push(measure(&ctx, &tx, committed, &plan, step, &data, arm)?);
            insert(&mut ctx, committed)?;
            prev = committed;
        }
    }
    ensure!(results.len() == 12);
    for n in 0..3 {
        for row in results.iter().skip(n).step_by(3) {
            ensure!(row["witness_lengths"] == results[n]["witness_lengths"] && row["tx_bytes"] == results[n]["tx_bytes"]);
        }
    }
    Ok(json!(results))
}

fn archive(name: &str) -> Result<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let data: Value = serde_json::from_slice(&fs::read(root.join("docs").join(format!("{name}.json")))?)?;
    let results = replay(data)?;
    let file = format!("{name}-groups.json");
    fs::write(root.join("target").join(&file), serde_json::to_string_pretty(&results)? + "\n")?;
    ensure!(results == serde_json::from_slice::<Value>(&fs::read(root.join("docs").join(file))?)?, "group measurements changed");
    Ok(results)
}

#[test]
fn archived_joint_chains() -> Result<()> {
    let first = archive("joint")?;
    let second = archive("joint-repeat")?;
    for i in 0..12 {
        let (a, b) = (&first[i], &second[i]);
        ensure!(a["tx_hash"] != b["tx_hash"]);
        for field in ["arm", "step", "tx_bytes", "witness_lengths"] {
            ensure!(a[field] == b[field]);
        }
        for (x, y) in a["groups"].as_array().unwrap().iter().zip(b["groups"].as_array().unwrap()) {
            ensure!(x["role"] == y["role"] && x["sha256"] == y["sha256"]);
            if x["role"] == "alice" || x["role"] == "bob" {
                ensure!(x["script"] != y["script"]);
            } else {
                ensure!(x["cycles"] == y["cycles"]);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a new locally signed deployment"]
fn fresh_joint_chain() -> Result<()> {
    let dir = std::env::var("RUN_DIR")?;
    let results = replay(serde_json::from_slice(&fs::read(Path::new(&dir).join("joint.json"))?)?)?;
    fs::write(Path::new(&dir).join("joint-groups.json"), serde_json::to_string_pretty(&results)? + "\n")?;
    Ok(())
}

#[test]
fn check_slots_before_and_after_signing() -> Result<()> {
    for raw in [include_str!("../../../docs/joint.json"), include_str!("../../../docs/joint-repeat.json")] {
        check_slots(serde_json::from_str(raw)?)?;
    }
    Ok(())
}

fn check_slots(data: Value) -> Result<()> {
    let codes = serde_json::from_value::<Vec<String>>(data["code_hashes"].clone())?;
    let mut observed = 0;
    for arm in ARMS {
        let plan = Plan::new(&data["deployment"], data["cellbase"].as_str().context("cellbase")?, &codes, arm)?;
        for step in Step::ALL {
            let actual = &data[arm.name][step.name()]["commit"]["tx"];
            let tx = packed_tx(actual)?;
            let n = tx.raw().inputs().len();
            let (msg, extra) = plan.messages(step, Change::None)?;
            let placeholder = layout(Some(&msg), &[0; 65]);
            let demo = Claim { absolute: 1, order: Order::MessageFirst, writer: true, raw: &placeholder };
            let token = Claim { absolute: n, order: Order::SealFirst, writer: true, raw: &extra };
            let check = |claims: &[Claim<'_>]| review_layout(n, &msg, &extra, claims);
            check(&[demo, token])?;
            check(&[token, demo])?;
            ensure!(check(&[demo, Claim { absolute: 1, ..token }]).is_err());
            ensure!(check(&[demo, Claim { absolute: n + 1, ..token }]).is_err());
            ensure!(check(&[Claim { order: Order::SealFirst, ..demo }, token]).is_err());
            ensure!(check(&[demo, Claim { order: Order::MessageFirst, ..token }]).is_err());
            ensure!(check(&[demo, Claim { writer: false, ..token }]).is_err());
            ensure!(check(&[demo]).is_err());
            let (_, other) = plan.messages(step, Change::Info)?;
            ensure!(check(&[demo, Claim { raw: &other, ..token }]).is_err());
            review_signed(actual, &msg, &extra)?;
            let mut swapped = actual.clone();
            swapped["witnesses"].as_array_mut().context("witnesses")?.swap(1, n);
            ensure!(packed_tx(&swapped)?.calc_tx_hash() == tx.calc_tx_hash());
            ensure!(review_signed(&swapped, &msg, &extra).is_err());
            ensure!(review_signed(&data[arm.name][step.name()]["resigned"]["tx"], &msg, &extra).is_err());
            // The pinned adapter requests this decoder on every slot.
            for witness in tx.witnesses() {
                ensure!(packed::WitnessArgs::from_slice(&witness.raw_data()).is_err());
                observed += 1;
            }
        }
    }
    ensure!(observed == 40);
    Ok(())
}
