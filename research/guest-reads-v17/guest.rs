// SPDX-License-Identifier: MIT
//! Record the bytes actually returned by the pinned CKB VM syscalls.
use super::*;
#[path = "delivery.rs"]
mod delivery;
#[path = "rebuild.rs"]
mod rebuild;
use ckb_testtool::{
    ckb_chain_spec::consensus::ConsensusBuilder,
    ckb_script::{
        ROOT_VM_ID, ScriptGroupType, TransactionScriptsVerifier, TxVerifyEnv, generate_ckb_syscalls,
        types::{DebugPrinter, Machine, SgData, VmContext, VmId},
    },
    ckb_types::core::{
        DepType, HeaderBuilder,
        cell::{CellMetaBuilder, ResolvedTransaction},
        hardfork::{CKB2021, CKB2023, HardForks},
    },
};
use ckb_vm::{
    CoreMachine, DefaultMachineRunner, Error, Memory, Syscalls,
    registers::{A0, A1, A2, A3, A4, A5, A7},
};
use std::sync::{Arc, Mutex};

type Core = <Machine as DefaultMachineRunner>::Inner;
type Hooks = Vec<Box<dyn Syscalls<Core>>>;
type Journal = Arc<Mutex<Vec<Read>>>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Read {
    call: u64,
    index: u64,
    source: u64,
    field: u64,
    offset: u64,
    requested: u64,
    returned: u64,
    status: u64,
    data: Vec<u8>,
}

struct Monitor {
    inner: Hooks,
    journal: Journal,
}

fn syscalls(id: &VmId, data: &SgData<Vm>, context: &VmContext<Vm>, journal: &Journal) -> Hooks {
    assert_eq!(*id, ROOT_VM_ID);
    let printer: DebugPrinter = Arc::new(|_, _| {});
    let inner = generate_ckb_syscalls(id, data, context, &printer);
    vec![Box::new(Monitor { inner, journal: journal.clone() })]
}

impl Syscalls<Core> for Monitor {
    fn initialize(&mut self, vm: &mut Core) -> Result<(), Error> {
        for hook in &mut self.inner {
            hook.initialize(vm)?;
        }
        Ok(())
    }
    fn ecall(&mut self, vm: &mut Core) -> Result<bool, Error> {
        let r = vm.registers();
        let [dst, len, offset, index, source, field, call] = [r[A0], r[A1], r[A2], r[A3], r[A4], r[A5], r[A7]];
        let read = matches!(call, 2051 | 2052 | 2061 | 2062 | 2071 | 2073 | 2074 | 2081 | 2083 | 2092);
        let requested = if read { vm.memory_mut().load64(&len)? } else { 0 };
        for hook in &mut self.inner {
            match hook.ecall(vm) {
                Ok(false) => continue,
                Ok(true) if read || call == 2091 => {
                    let status = vm.registers()[A0];
                    let (index, source, field, requested, returned) = match call {
                        2091 => (source, field, 0, len, index),
                        2051 | 2052 | 2061 | 2062 => (0, 0, 0, requested, vm.memory_mut().load64(&len)?),
                        _ => (
                            index,
                            source,
                            if matches!(call, 2081 | 2083) { field } else { 0 },
                            requested,
                            vm.memory_mut().load64(&len)?,
                        ),
                    };
                    let copied = if status == 0 { requested.min(returned) } else { 0 };
                    let data = if copied == 0 { vec![] } else { vm.memory_mut().load_bytes(dst, copied)?.to_vec() };
                    self.journal.lock().unwrap().push(Read {
                        call,
                        index,
                        source,
                        field,
                        offset,
                        requested,
                        returned,
                        status,
                        data,
                    });
                    return Ok(true);
                }
                other => panic!("unexpected syscall {call}: {other:?}"),
            }
        }
        Ok(false)
    }
}
pub(super) fn check(ctx: &Vm, label: &str, tx: &packed::Transaction, review: &Review, exit: i8) -> Result<()> {
    let head = review.coverage.group_inputs[0];
    let cell = |point: packed::OutPoint| {
        let (output, data) = ctx.get_cell(&point).context("missing input or verifier")?;
        Ok(CellMetaBuilder::from_cell_output(output, data).out_point(point).build())
    };
    let view = tx.clone().into_view();
    let resolved = Arc::new(ResolvedTransaction {
        resolved_inputs: view.inputs().into_iter().map(|input| cell(input.previous_output())).collect::<Result<_>>()?,
        resolved_cell_deps: view
            .cell_deps()
            .into_iter()
            .map(|dep| {
                ensure!(dep.dep_type() == DepType::Code.into());
                cell(dep.out_point())
            })
            .collect::<Result<_>>()?,
        resolved_dep_groups: vec![],
        transaction: view,
    });

    let owner = resolved.resolved_inputs[head].cell_output.lock().calc_script_hash();
    let consensus = Arc::new(
        ConsensusBuilder::default()
            .hardfork_switch(HardForks { ckb2021: CKB2021::new_dev_default(), ckb2023: CKB2023::new_dev_default() })
            .build(),
    );
    let env = Arc::new(TxVerifyEnv::new_submit(&HeaderBuilder::default().number(0).build()));
    let journal = Journal::default();
    let vm = TransactionScriptsVerifier::<_, _, Machine>::new_with_generator(
        resolved.clone(),
        ctx.clone(),
        consensus.clone(),
        env.clone(),
        syscalls,
        journal.clone(),
    );
    let group = vm.find_script_group(ScriptGroupType::Lock, &owner).context("no matching Lock")?;
    ensure!(group.input_indices == review.coverage.group_inputs);
    let seen = vm.detailed_run(group, CEILING)?;
    let oracle = TransactionScriptsVerifier::new(resolved.clone(), ctx.clone(), consensus, env);
    let expected = oracle.detailed_run(
        oracle.find_script_group(ScriptGroupType::Lock, &owner).context("missing original group")?,
        CEILING,
    )?;

    ensure!(
        seen.exit_code == exit
            && seen.exit_code == expected.exit_code
            && seen.consumed_cycles == expected.consumed_cycles
    );
    let rows = journal.lock().unwrap();
    let check = |calls: &[Read]| rebuild::check(calls, &resolved, review, exit);
    check(&rows).with_context(|| format!("review {label} at {head}"))?;
    let rejected = challenge(&rows, matches!(review.coverage.profile, Profile::SecpSighash {}), check)?;

    let lock = resolved.resolved_inputs[head].cell_output.lock();
    let deps = &resolved.resolved_cell_deps;
    let (program, hash_type) = match review.coverage.profile {
        Profile::SecpSighash {} => ("32acace3ce8cce6beda78410efcc1da711736995d91bfbaa9465dc62db79d02f", 0),
        Profile::ResolvedSegment { .. } => ("03c4135f09055a407bbc31dd6ee492a89f9cb6717db4ad74b4ff8ab297da37fd", 4),
        Profile::ResolvedInputs { .. } => ("fc68c93af878f8f61786ca2fba4744179fb3b5b749372899da0d4099069d371b", 4),
        _ => bail!("unknown Lock"),
    };
    let position = delivery::unique_image(deps, program)?;
    let code = deps[position].mem_cell_data.as_deref().context("Lock bytes")?;
    ensure!(u8::from(lock.hash_type()) == hash_type && lock.code_hash().as_slice() == ckb_hash(code));
    let verifier = if hash_type == 0 {
        code
    } else {
        let index = delivery::unique_image(deps, delivery::AUTH)?;
        deps[index].mem_cell_data.as_deref().context("auth")?
    };
    // Keep group sources as exact hexadecimal values outside JavaScript's safe integers.
    let calls: Vec<_> = rows
        .iter()
        .map(|r| {
            json!({
                "call": r.call, "source": format!("{:#x}", r.source), "index": r.index, "field": r.field,
                "offset": r.offset, "requested": r.requested, "extent": r.returned, "status": r.status,
                "bytes": r.data.len(), "sha256": delivery::sha(&r.data),
            })
        })
        .collect();
    let line = json!({
        "step":label, "group":group.input_indices, "owner":hex0x(owner.as_slice()),
        "transaction":hex0x(tx.calc_tx_hash().as_slice()), "packed":review.packed_hash,
        "digest":hex0x(&review.digest),"descriptor":review.descriptor,"profile":review.coverage.profile,
        "exit":exit,"cycles":seen.consumed_cycles, "lock":program,"verifier":hex0x(&ckb_hash(verifier)),
        "calls":calls,"updates":review.coverage.updates,"controls":rejected
    });
    let path = Path::new(&std::env::var("RUN_DIR")?).join("reads.jsonl");
    writeln!(fs::OpenOptions::new().create(true).append(true).open(path)?, "{line}")?;
    Ok(())
}

fn challenge(rows: &[Read], standard: bool, check: impl Fn(&[Read]) -> Result<()>) -> Result<usize> {
    let mut changed = rows.to_vec();
    let mut rejected = 0;
    let mut refuse = |index: usize, edit: fn(&mut Read)| -> Result<()> {
        edit(&mut changed[index]);
        ensure!(check(&changed).is_err(), "accepted altered read {index}");
        changed[index].clone_from(&rows[index]);
        rejected += 1;
        Ok(())
    };
    let witness = rows.iter().position(|r| r.call == 2074 && !r.data.is_empty()).context("witness")?;
    let input = rows.iter().position(|r| r.call == if standard { 2052 } else { 2071 }).context("input")?;
    let tx = rows.iter().position(|r| r.call == if standard { 2061 } else { 2051 }).context("transaction")?;
    let eof = rows.iter().position(|r| r.status == 1).context("termination")?;
    let loader = rows.iter().position(|r| r.call == if standard { 2092 } else { 2091 }).context("auth image")?;
    refuse(witness, |r| r.source ^= 0x0100_0000_0000_0000)?;
    refuse(witness, |r| r.data[0] ^= 1)?;
    refuse(tx, |r| r.offset += 1)?;
    refuse(tx, |r| r.requested -= 1)?;
    refuse(tx, |r| r.returned -= 1)?;
    refuse(input, |r| r.index += 1)?;
    refuse(input, |r| r.data[0] ^= 1)?;
    refuse(eof, |r| r.status = 0)?;
    refuse(loader, |r| r.index += 1)?;
    refuse(loader, |r| r.data[0] ^= 1)?;
    changed.swap(0, 1);
    ensure!(check(&changed).is_err());
    ensure!(check(&rows[..rows.len() - 1]).is_err());
    Ok(rejected + 2)
}
