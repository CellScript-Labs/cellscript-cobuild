// SPDX-License-Identifier: MIT
// Included in groups::watch. Keep the driver recorder independent of the
// SDK and supply both consumers with events from the same execution.
use cellscript_ckb_adapter::signing::VerifierTrace;
use cost_trace::ChildEvent;
use std::rc::Rc;

mod status {
    use super::*;
    include!("status.rs");
}

pub fn checked(ctx: &Vm, tx: &TransactionView, script: &packed::Script, exit: i8, trace: VerifierTrace) -> Result<Value> {
    observe(ctx, tx, script, exit, &[], Some(trace), false)
}

fn observe(
    ctx: &Vm,
    tx: &TransactionView,
    script: &packed::Script,
    exit: i8,
    reviews: &[Value],
    trace: Option<VerifierTrace>,
    wrong_exit: bool,
) -> Result<Value> {
    let exits = Rc::new(RefCell::new(Vec::new()));
    let recorder = exits.clone();
    let children = trace.clone();
    let transport = trace.as_ref().map(|_| status::Monitor::new(ctx, tx)).transpose()?.map(|log| Rc::new(RefCell::new(log)));
    let parent_log = transport.clone();
    let child_log = transport.clone();
    let mut result = cost_trace::with_root_observer(
        Box::new(move |machine, pc| {
            step(machine, pc).expect("CPC digest recorder");
            if let Some(log) = &parent_log {
                log.borrow_mut().step(machine, pc).expect("CPC SPAWN/WAIT");
            }
            if let Some(parent) = &trace {
                let regs: [u64; 32] = machine.registers().try_into().unwrap();
                parent
                    .step(pc, &regs, |address, target| {
                        let Ok(bytes) = machine.memory_mut().load_bytes(address, target.len() as u64) else {
                            return false;
                        };
                        target.copy_from_slice(&bytes);
                        true
                    })
                    .expect("bounded signing ABI");
            }
        }),
        || {
            cost_trace::with_child_observer(
                Box::new(move |event| match event {
                    ChildEvent::Load { vm, program, argv } => {
                        if let Some(log) = &child_log {
                            log.borrow_mut().loaded(vm, program, argv.iter().map(|arg| arg.to_vec()).collect());
                        }
                        for arg in argv {
                            argument(vm, arg);
                        }
                        if let Some(trace) = &children {
                            trace.child(vm, program, argv).expect("verifier load");
                        }
                    }
                    ChildEvent::Exit { vm, status } => {
                        recorder.borrow_mut().push((vm, status));
                        if let Some(trace) = &children {
                            if wrong_exit {
                                // Only the SDK receives the altered event. The driver
                                // retains the real exit and the unmodified Type report.
                                assert!(trace.child_exit(vm, status ^ 1).is_err());
                            } else {
                                trace.child_exit(vm, status).expect("verifier exit");
                            }
                        }
                    }
                }),
                || inspect(ctx, tx, script, exit, reviews),
            )
        },
    )?;
    let exits = Rc::into_inner(exits).context("retained exit recorder")?.into_inner();
    if let Some(log) = transport {
        Rc::into_inner(log).context("retained process recorder")?.into_inner().finish(tx, exit, &exits, &result)?;
    }
    let children = result["children"].as_array_mut().context("missing verifier calls")?;
    ensure!(exits.len() == children.len(), "incomplete verifier exits");
    for (child, (vm, status)) in children.iter_mut().zip(exits) {
        ensure!(child["id"] == vm, "unexpected verifier exit order");
        child["status"] = json!(status);
    }
    Ok(result)
}

pub fn altered_exit(ctx: &Vm, tx: &TransactionView, script: &packed::Script, trace: VerifierTrace) -> Result<Value> {
    // The first dispatch runs a single rejecting verifier.
    observe(ctx, tx, script, 48, &[], Some(trace), true)
}
