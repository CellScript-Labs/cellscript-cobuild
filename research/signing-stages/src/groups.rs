// SPDX-License-Identifier: MIT
use super::*;
use ckb_testtool::ckb_script::ScriptGroupType;
#[allow(dead_code)]
#[path = "../../../target/stages/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[path = "../../../target/stages/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;

pub fn measure(ctx: &Vm, tx: &TransactionView, ty: &Value, total: u64, children: usize) -> Result<Value> {
    let mut scripts = Vec::new();
    for input in tx.inputs().into_iter() {
        let (out, _) = ctx.get_cell(&input.previous_output()).context("live input")?;
        scripts.push((out.lock(), ScriptGroupType::Lock, vec![0]));
    }
    let mut deps = vec![3];
    deps.extend(std::iter::repeat_n(2, children));
    scripts.push((script(ty)?, ScriptGroupType::Type, deps));
    let mut sum = 0;
    let mut rows = vec![];
    for (script, role, deps) in scripts {
        let trace = cost_trace::measure(ctx, tx, &script, role, MAX);
        ensure!(trace.status == "measured" && trace.exit_code == Some(0), "{:?}", trace.unavailable_reason);
        ensure!(trace.vms.len() == deps.len());
        let cycles = trace.authoritative_cycles.context("cycles")?;
        sum += cycles;
        let mut images = vec![];
        for (image, dep) in trace.vms.iter().zip(deps) {
            let (_, code) = ctx.get_cell(&tx.cell_deps().get(dep).context("dep")?.out_point()).context("code")?;
            ensure!(sha256_hex(&code) == format!("0x{}", image.program_sha256));
            images.push(json!({"code_dep":dep,"elf_bytes":code.len(),"sha256":image.program_sha256,
                "stack_bytes":image.observed_stack_bytes,"touched_guest_bytes":image.touched_guest_page_bytes,
                "instructions":image.instructions.values().sum::<u64>()}));
            #[cfg(feature = "cpc")]
            {
                let item = images.last_mut().unwrap();
                item["instruction_cycles"] = json!(image.pcs.values().map(|x| x.instruction_cycles).sum::<u64>());
                item["synchronous_syscall_cycles"] = json!(image.pcs.values().map(|x| x.synchronous_syscall_cycles).sum::<u64>());
                item["syscalls"] = json!(image.syscalls);
            }
        }
        rows.push(json!({"script":hex0x(script.calc_script_hash().as_slice()),"cycles":cycles,"images":images}));
        #[cfg(feature = "cpc")]
        {
            rows.last_mut().unwrap()["scheduler_and_loading_cycles"] = json!(trace.scheduler_and_loading_cycles.context("scheduler")?);
        }
    }
    ensure!(sum == total, "{sum} vs {total}");
    Ok(json!(rows))
}
