// SPDX-License-Identifier: MIT
// Included in groups::watch::status. Observe the caller before each
// instruction, including the first instruction after a scheduler return.
use cellscript::verifier_status::{ProcessEvent, StatusOutcome, review_status_verifier};
use cellscript::witness_payload::{WitnessBytesOwner, WitnessBytesViewType, bounded_witness};
use ckb_vm::registers::A7;

const SPAWN: u64 = 2601;
const WAIT: u64 = 2602;

enum Pending {
    Spawn(u64),
    Wait(u64, u64),
}

pub(super) struct Monitor {
    program: Bytes,
    pending: Option<Pending>,
    running: Option<u64>,
    sent: Vec<Vec<Vec<u8>>>,
    loaded: Vec<(u64, Vec<Vec<u8>>)>,
    waited: Vec<(u64, i8)>,
}

impl Monitor {
    pub(super) fn new(ctx: &Vm, tx: &TransactionView) -> Result<Self> {
        let resolved = cost_measurement::resolve_transaction(ctx, tx).map_err(anyhow::Error::msg)?;
        let dep = resolved.resolved_cell_deps.get(2).context("CPC CellDep")?;
        let program = dep.mem_cell_data.clone().context("missing verifier data")?;
        ensure!(program.as_ref() == fs::read(std::env::var("AUTH_BIN")?)?.as_slice());
        Ok(Self { program, pending: None, running: None, sent: vec![], loaded: vec![], waited: vec![] })
    }

    pub(super) fn step(&mut self, machine: &mut impl CoreMachine<REG = u64>, pc: u64) -> Result<()> {
        if let Some(returned) = self.pending.take() {
            ensure!(machine.registers()[A0] == 0, "CPC process syscall failed");
            match returned {
                Pending::Spawn(ptr) => {
                    let pid = machine.memory_mut().load64(&ptr)?;
                    ensure!(pid > 0 && !self.waited.iter().any(|(old, _)| *old == pid));
                    self.running = Some(pid);
                }
                Pending::Wait(pid, ptr) => {
                    let status = machine.memory_mut().load8(&ptr)? as u8 as i8;
                    self.waited.push((pid, status));
                }
            }
        }
        let op = machine.registers()[A7];
        if !matches!(op, SPAWN | WAIT) || machine.memory_mut().load32(&pc)? != 0x73 {
            return Ok(());
        }
        let regs = machine.registers();
        if op == WAIT {
            let pid = self.running.take().context("WAIT without SPAWN")?;
            ensure!(regs[A0] == pid);
            self.pending = Some(Pending::Wait(pid, regs[A1]));
            return Ok(());
        }
        ensure!(self.running.is_none() && self.sent.len() == self.waited.len());
        ensure!([regs[A0], regs[A1], regs[A2], regs[A3]] == [2, 3, 0, 0], "expected whole CellDep 2");
        let ptr = regs[A4];
        let mem = machine.memory_mut();
        ensure!(mem.load64(&ptr)? == 4 && mem.load64(&(ptr + 24))? == 0);
        let argv = mem.load64(&(ptr + 8))?;
        let mut args = vec![];
        for (i, max) in [2, 208, 64, 40].into_iter().enumerate() {
            let start = mem.load64(&(argv + 8 * i as u64))?;
            let mut arg = vec![];
            loop {
                let byte = mem.load8(&(start + arg.len() as u64))? as u8;
                if byte == 0 {
                    break;
                }
                ensure!(arg.len() < max, "unterminated CPC argument");
                arg.push(byte);
            }
            args.push(arg);
        }
        self.sent.push(args);
        self.pending = Some(Pending::Spawn(mem.load64(&(ptr + 16))?));
        Ok(())
    }

    pub(super) fn loaded(&mut self, vm: u64, program: &[u8], argv: Vec<Vec<u8>>) {
        assert_eq!(program, self.program.as_ref(), "loaded image differs from resolved CellDep");
        assert_eq!(self.sent.get(self.loaded.len()), Some(&argv), "CPC loader argv");
        self.loaded.push((vm, argv));
    }

    pub(super) fn finish(self, tx: &TransactionView, exit: i8, exits: &[(u64, i8)], result: &Value) -> Result<()> {
        ensure!(self.pending.is_none() && self.running.is_none(), "incomplete SPAWN/WAIT");
        ensure!(self.sent.len() == self.loaded.len() && self.loaded.len() == exits.len());
        ensure!(!exits.is_empty() && self.waited.as_slice() == exits, "WAIT differs from child exit stream");
        let root = PathBuf::from(std::env::var("RUN_DIR")?);
        let metadata = serde_json::from_slice(&fs::read(root.join("bundle/metadata.json"))?)?;
        let witnesses = tx.witnesses().into_iter().map(|w| w.raw_data()).collect::<Vec<_>>();
        let view = WitnessBytesViewType { owner: WitnessBytesOwner::Lock, maximum: 2 * (4 + 104 + 96) };
        let field = bounded_witness(&witnesses, 1, view).map_err(|error| anyhow::anyhow!("{}", error.name()))?;
        ensure!(field.offset == 20 && field.offset + field.bytes.len() == witnesses[field.slot].len());
        ensure!(field.bytes == crate::session::lock(tx, field.slot)?.as_ref());
        let mut cursor = 0;
        let mut reviews = vec![];
        let mut expected = 0;
        for ((vm, argv), &(pid, child_exit)) in self.loaded.into_iter().zip(exits) {
            ensure!(vm == pid && expected == 0, "wrong process or dispatch after rejection");
            let parts = argv.iter().map(hex::decode).collect::<std::result::Result<Vec<_>, _>>()?;
            let [algorithm, sent, digest, key] = parts.as_slice() else { bail!("unexpected CPC argument count") };
            let width = match algorithm.as_slice() {
                [0] => {
                    let prefix = field.bytes.get(cursor..cursor + 4).context("missing ECDSA length")?;
                    cursor += 4;
                    let size = u32::from_le_bytes(prefix.try_into()?) as usize;
                    ensure!((41..=104).contains(&size));
                    size
                }
                [7] => 96,
                _ => bail!("unknown CPC algorithm"),
            };
            let proof = field.bytes.get(cursor..cursor + width).context("short CPC proof")?;
            ensure!(sent.as_slice() == proof);
            let inputs = [algorithm.as_slice(), proof, digest.as_slice(), key.as_slice()];
            let review = review_status_verifier(&metadata, "cpc-auth", &self.program, &inputs, ProcessEvent::Waited { child_exit })?;
            ensure!(review.argv == argv);
            match review.outcome {
                StatusOutcome::Resumed if child_exit == 0 => {}
                StatusOutcome::ChildRejection { child_exit: 1, parent_exit: 48, protocol: Some(_) } => expected = 48,
                _ => bail!("unexpected CPC verifier outcome"),
            }
            reviews.push(json!({"pid":pid, "wait":child_exit, "review":review, "witness_offset":field.offset + cursor}));
            cursor += width;
        }
        ensure!(exit == expected);
        ensure!(exit != 0 || cursor == field.bytes.len());
        let packed = tx.data();
        let hash = ckb_hash_hex(packed.as_slice());
        ensure!(result["transaction"] == hash);
        let file = root.join(format!("private-status-{hash}.json"));
        let bytes = serde_json::to_vec(&json!({
            "packed":hex::encode(packed.as_slice()),"reviews":reviews,
            "lock":{"slot":field.slot,"offset":field.offset,"length":field.bytes.len()}
        }))?;
        if file.exists() {
            ensure!(fs::read(file)? == bytes, "different verifier trace for identical transaction");
        } else {
            fs::write(file, bytes)?;
        }
        Ok(())
    }
}
