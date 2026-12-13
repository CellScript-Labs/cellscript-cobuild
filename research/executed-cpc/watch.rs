// SPDX-License-Identifier: MIT
//! Diagnostic replay. Never change the transaction, guest, arguments or verifier results.
use super::*;
use ckb_vm::{
    CoreMachine, Error, Memory,
    registers::{A0, A1, A2, A3, A4, A5, RA},
};
use std::cell::RefCell;

#[derive(Default)]
struct Observation {
    pc: u64,
    caller: (u64, u64),
    pending: Option<(u64, u64)>,
    call: Value,
    children: std::collections::BTreeMap<u64, Vec<Vec<u8>>>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Observation>> = const {RefCell::new(None)};
}

pub fn argument(id: u64, bytes: &[u8]) {
    ACTIVE.with(|slot| {
        if let Some(o) = slot.borrow_mut().as_mut() {
            assert!(bytes.len() <= 208);
            let args = o.children.entry(id).or_default();
            assert!(args.len() < 4);
            args.push(hex::decode(bytes).unwrap());
        }
    })
}

fn bytes(machine: &mut impl CoreMachine<REG = u64>, ptr: u64, max: u64) -> Result<Vec<u8>, Error> {
    let len = machine.memory_mut().load64(&ptr.checked_sub(8).unwrap())?;
    assert!(len <= max);
    if len == 0 {
        return Ok(vec![]);
    }
    Ok(machine.memory_mut().load_bytes(ptr, len)?.to_vec())
}

pub fn step(machine: &mut impl CoreMachine<REG = u64>, pc: u64) -> Result<(), Error> {
    ACTIVE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(o) = slot.as_mut() else { return Ok(()) };
        if let Some((ret, out)) = o.pending
            && pc == ret
        {
            assert_eq!(machine.registers()[A0], 0);
            let returned = machine.memory_mut().load_bytes(out, 32)?;
            o.call["digest"] = json!(hex0x(&returned));
            o.pending = None;
        }
        if o.pc != pc {
            return Ok(());
        }
        assert!(o.call.is_null());
        let regs = machine.registers();
        let [off, len, prefix, suffix, domain, out, ret] = [regs[A0], regs[A1], regs[A2], regs[A3], regs[A4], regs[A5], regs[RA]];
        assert!(o.caller.0 < ret && ret <= o.caller.1);
        let mut scalar = |addr: u64| -> Result<u64, Error> {
            assert_eq!(machine.memory_mut().load64(&addr.checked_sub(8).unwrap())?, 1);
            machine.memory_mut().load64(&addr)
        };
        let start = scalar(off)?;
        let size = scalar(len)?;
        o.call = json!({"entry":pc,"return":ret,"start":start,"size":size,
                "prefix":hex0x(&bytes(machine,prefix,256)?),"suffix":hex0x(&bytes(machine,suffix,256)?),
                "domain":hex0x(&bytes(machine,domain,16)?)});
        o.pending = Some((ret, out));
        Ok(())
    })
}

fn one<'a>(rows: &'a Value, filter: impl Fn(&Value) -> bool) -> Result<&'a Value> {
    let mut hits = rows.as_array().context("rows")?.iter().filter(|v| filter(v));
    let item = hits.next().context("missing entry")?;
    ensure!(hits.next().is_none(), "ambiguous entry");
    Ok(item)
}

fn begin(dir: &Path, script: &packed::Script) -> Result<u64> {
    let read = |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(dir.join("bundle").join(name))?)?) };
    let meta = read("metadata.json")?;
    let record = read("record.json")?;
    ensure!(record["artifact_hash"] == meta["artifact_hash"] && record["artifact_hash"] == hex::encode(script.code_hash().as_slice()));
    let site = one(&meta["runtime"]["signing_transcripts"], |_| true)?;
    ensure!(site["kind"] == "packed" && site["entry"] == "helper:policy_digest");
    let owner = one(&record["entries"], |e| e["id"] == site["entry"])?;
    ensure!(one(&owner["typed_blocks"], |_| true)?["id"] == site["block"]);
    let symbol = "__ckb_transaction_blake2b_personalized";
    let runtime = one(&record["entries"], |e| e["kind"] == "runtime" && e["name"] == symbol)?;
    let block = one(&record["blocks"], |b| b["id"] == runtime["entry_block"])?;
    ensure!(block["machine_label"] == symbol && block["owner_entry"] == runtime["id"] && block["reachable"] == true);
    let edge = one(&record["edges"], |e| e["to"] == block["id"] && e["kind"] == "call")?;
    let caller = one(&record["blocks"], |b| b["id"] == edge["from"])?;
    ensure!(caller["owner_entry"] == site["entry"] && caller["reachable"] == true);
    let pc = block["range"]["start"].as_u64().context("entry")?;
    let range = &caller["range"];
    let caller = (range["start"].as_u64().context("start")?, range["end"].as_u64().context("end")?);
    ACTIVE.with(|slot| assert!(slot.replace(Some(Observation { pc, caller, ..Default::default() })).is_none()));
    Ok(pc)
}

pub fn measure(ctx: &Vm, tx: &TransactionView, ty: &Value, label: &str, exit: i8, reviews: &[Value]) -> Result<()> {
    let root = PathBuf::from(std::env::var("RUN_DIR")?);
    let script = script(ty)?;
    let pc = begin(&root, &script)?;
    let trace = cost_trace::measure(ctx, tx, &script, ScriptGroupType::Type, MAX);
    let o = ACTIVE.with(|slot| slot.take().unwrap());
    ensure!(o.pending.is_none());
    ensure!(trace.status == "measured" && trace.exit_code == Some(exit), "{label}: {:?}", trace.unavailable_reason);
    ensure!(trace.stepped_cycles == trace.authoritative_cycles && trace.authoritative_cycles.is_some());
    ensure!(trace.vms.len() == 1 + o.children.len());
    let hash = crate::cpc::digest(tx, &script);
    let call = &o.call;
    let vm = &trace.vms[0];
    ensure!(vm.vm_id == 0 && vm.generation == 0);
    let elf = fs::read(root.join("bundle/receipt.elf"))?;
    ensure!(format!("0x{}", vm.program_sha256) == sha256_hex(&elf) && ckb_hash(&elf) == script.code_hash().as_slice());
    ensure!(vm.pcs.get(&pc).map_or(0, |p| p.attempts) == u64::from(!call.is_null()));
    if !call.is_null() {
        ensure!(call["start"] == 12 && call["size"] == tx.data().raw().as_slice().len());
        ensure!(call["domain"] == hex0x(b"cs-cpc-auth-v1") && call["suffix"] == "0x");
        ensure!(call["prefix"] == hex0x(script.calc_script_hash().as_slice()));
        ensure!(call["digest"] == hex0x(&hash));
    }
    if exit == 0 {
        ensure!(reviews.len() == 2 && !call.is_null());
        for r in reviews {
            ensure!(r["digest"] == call["digest"] && r["members"].as_array().context("members")?.len() == o.children.len());
        }
    }
    let mut children = vec![];
    let verifier = fs::read(std::env::var("AUTH_BIN")?)?;
    let extra = crate::session::lock(tx, 1)?;
    let mut next = 0usize;
    for (i, child) in trace.vms.iter().skip(1).enumerate() {
        ensure!(format!("0x{}", child.program_sha256) == sha256_hex(&verifier) && child.generation == 0);
        let args = o.children.get(&child.vm_id).context("missing child")?;
        let [selector, proof, digest, key] = args.as_slice() else { bail!("unexpected child argv") };
        ensure!(selector.len() == 1 && key.len() == 20 && digest == &hash && !call.is_null());
        let algorithm = selector[0];
        ensure!(matches!(algorithm, 0 | 7));
        if algorithm == 0 {
            ensure!(extra.get(next..next + 4) == Some(&(proof.len() as u32).to_le_bytes()[..]));
            next += 4;
        } else {
            ensure!(proof.len() == 96);
        }
        ensure!(extra.get(next..next + proof.len()) == Some(proof.as_slice()));
        next += proof.len();
        for r in reviews {
            let member = &r["members"][i];
            ensure!(member["algorithm"] == algorithm && member["verifier"] == ckb_hash_hex(&verifier));
            ensure!(member["key"] == hex0x(&[key.as_slice(), &[0; 12]].concat()));
        }
        children.push(json!({"id":child.vm_id,"algorithm":algorithm,"proof_bytes":proof.len(),"proof_hash":ckb_hash_hex(proof),
            "digest":hex0x(digest),"key":hex0x(key)}));
    }
    if exit == 0 {
        ensure!(next == extra.len())
    }
    let out = root.join("observed.json");
    let mut report: Value = if out.exists() { serde_json::from_slice(&fs::read(&out)?)? } else { json!({}) };
    ensure!(report.get(label).is_none());
    report[label] = json!({"exit":exit,"call":call,"verifier":ckb_hash_hex(&verifier),"children":children,
        "transaction":ckb_hash_hex(tx.data().as_slice()),"type_cycles":trace.authoritative_cycles});
    fs::write(out, serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}
