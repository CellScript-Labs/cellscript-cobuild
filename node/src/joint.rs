//! A two-party Spore transfer with a rotating Co-Build receipt.
//! Both Type scripts run on every step. The original Locks verify both signatures.
use super::*;
use framing::{Claim, Order, fields, share};
use lifecycle::{build, dep, typed};
use spore::Operation;

pub const PROGRAMS: [&str; 6] = [
    FILES[0],
    FILES[1],
    FILES[3],
    FILES[4],
    ".deps/cellscript-spore/target/upstream.elf",
    ".deps/cellscript-spore/target/artifacts/spore.elf",
];

#[derive(Clone, Copy)]
pub struct Arm {
    pub name: &'static str,
    first: usize,
    demo: usize,
    token: usize,
}

pub const ARMS: [Arm; 4] = [
    Arm { name: "original", first: 6, demo: 2, token: 4 },
    Arm { name: "cobuild_only", first: 9, demo: 3, token: 4 },
    Arm { name: "spore_only", first: 12, demo: 2, token: 5 },
    Arm { name: "cellscript", first: 15, demo: 3, token: 5 },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    Mint,
    Transfer,
    Burn,
}

impl Step {
    const ALL: [Self; 3] = [Self::Mint, Self::Transfer, Self::Burn];

    fn name(self) -> &'static str {
        match self {
            Self::Mint => "mint",
            Self::Transfer => "transfer",
            Self::Burn => "burn",
        }
    }

    fn sources(self, previous: &Value, arm: Arm) -> Vec<Source<'_>> {
        let range = if self == Self::Mint { arm.first..arm.first + 3 } else { 0..2 };
        range.map(|i| (previous, i)).collect()
    }
}

struct Plan {
    alice: Value,
    bob: Value,
    first: Value,
    second: Value,
    id: [u8; 32],
    token: Value,
    payload: Vec<u8>,
    deps: Vec<Value>,
}

impl Plan {
    fn new(deployment: &Value, base: &str, codes: &[String], arm: Arm) -> Result<Self> {
        let hash = committed_transaction_hash(deployment)?;
        let alice = deployment["tx"]["outputs"][PROGRAMS.len()]["lock"].clone();
        let bob = deployment["tx"]["outputs"][PROGRAMS.len() + 1]["lock"].clone();
        ensure!(alice != bob);
        for (i, (lock, tag)) in [(&alice, b"a".as_slice()), (&bob, b"b"), (&alice, b"more")].into_iter().enumerate() {
            ensure!(lock["code_hash"] == codes[1] && lock["hash_type"] == "data2");
            ensure!(deployment["tx"]["outputs"][arm.first + i] == output(UNIT, lock));
            ensure!(deployment["tx"]["outputs_data"][arm.first + i] == hex0x(tag));
        }
        let prev: packed::OutPoint =
            serde_json::from_value::<ckb_jsonrpc_types::OutPoint>(out_point(hash, arm.first as u64))?.into();
        let input = packed::CellInput::new_builder().previous_output(prev).build();
        let id = ckb_hash(&[input.as_slice(), &1u64.to_le_bytes()].concat());
        let ty = |index: usize, args: &[u8]| json!({"code_hash": codes[index], "hash_type":"data2", "args":hex0x(args)});
        Ok(Self {
            alice,
            bob,
            first: ty(arm.demo, &[1]),
            second: ty(arm.demo, &[2]),
            id,
            token: ty(arm.token, &id),
            payload: spore::spore_data(b"text/plain", b"Signed transfer with a separate receipt"),
            deps: vec![dep(hash, 0), dep(base, 3), dep(hash, 1), dep(hash, arm.demo as u64), dep(hash, arm.token as u64)],
        })
    }

    // The receipt keeps a copy of the Spore identifier. This association is a builder
    // invariant and a signer commitment. The Type demo checks nonempty data only.
    fn body(&self, step: Step, sources: &[Source<'_>]) -> Result<Value> {
        let (outputs, data) = match step {
            Step::Mint => (
                vec![typed(2 * UNIT, &self.alice, &self.first), typed(UNIT, &self.bob, &self.token)],
                vec![hex0x(&self.id), hex0x(&self.payload)],
            ),
            Step::Transfer => (
                vec![typed(2 * UNIT, &self.bob, &self.second), typed(UNIT, &self.alice, &self.token)],
                vec![hex0x(&self.id), hex0x(&self.payload)],
            ),
            Step::Burn => (vec![output(2 * UNIT, &self.bob), output(UNIT, &self.alice)], vec!["0x".into(), "0x".into()]),
        };
        build(sources, outputs, data, &self.deps)
    }

    fn messages(&self, step: Step, change: Change) -> Result<(Vec<u8>, Vec<u8>)> {
        let wrong = change == Change::Demo;
        let mint = if wrong { b"BURN" } else { b"MINT" };
        let burn = if wrong { b"MINT" } else { b"BURN" };
        let msg = match step {
            Step::Mint => message(&[(&self.first, mint)])?,
            Step::Transfer => message(&[(&self.second, mint), (&self.first, b"BURN")])?,
            Step::Burn => message(&[(&self.second, burn)])?,
        };
        let from = script(&self.bob)?;
        let to = script(&self.alice)?;
        let mut digest = ckb_hash(&self.payload);
        let mut id = self.id;
        let mut recipient = to.as_slice();
        if change == Change::Token {
            match step {
                Step::Mint => digest[0] ^= 1,
                Step::Transfer => recipient = from.as_slice(),
                Step::Burn => id[0] ^= 1,
            }
        }
        let op = match step {
            Step::Mint => Operation::Mint { to: from.as_slice(), digest: &digest },
            Step::Transfer => Operation::Transfer { from: from.as_slice(), to: recipient },
            Step::Burn => Operation::Burn { from: to.as_slice() },
        };
        let mut extra = spore::envelope(script(&self.token)?.calc_script_hash().as_slice(), &spore::action(&id, op));
        if change == Change::Info {
            extra[52] ^= 1;
        } // script_info_hash of the sole Spore Action
        if change == Change::Empty {
            extra.clear();
        }
        Ok((msg, extra))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Change {
    None,
    Info,
    Demo,
    Token,
    Empty,
}

// A whole-slot writer must satisfy its reader at the declared position. Neither
// version gets to treat the other version's tag as sufficient identification.
fn review_layout(inputs: usize, msg: &[u8], extra: &[u8], proposed: &[Claim<'_>]) -> Result<()> {
    ensure!((2..=3).contains(&inputs) && proposed.len() == 2);
    let placeholder = layout(Some(msg), &[0; 65]);
    let reads = [
        Claim { absolute: 1, writer: false, order: Order::MessageFirst, raw: &placeholder },
        Claim { absolute: inputs, writer: false, order: Order::SealFirst, raw: extra },
    ];
    for reader in reads {
        let mut found = proposed.iter().filter(|c| c.absolute == reader.absolute);
        let writer = *found.next().context("missing writer")?;
        ensure!(found.next().is_none(), "competing writers");
        share(writer, reader).map_err(|e| anyhow::anyhow!("slot {}: {e:?}", reader.absolute))?;
        ensure!(
            fields(writer.raw, if reader.order == Order::SealFirst { Order::MessageFirst } else { Order::SealFirst }).is_none()
        );
    }
    Ok(())
}

// Check that signing filled the two declared seals and preserved every other byte.
fn review_signed(tx: &Value, msg: &[u8], extra: &[u8]) -> Result<()> {
    let bytes = packed_tx(tx)?;
    let n = bytes.raw().inputs().len();
    let slots = bytes.witnesses();
    ensure!((2..=3).contains(&n) && slots.len() == n + 1);
    for (i, w) in slots.into_iter().enumerate() {
        let raw = w.raw_data();
        if i == n {
            ensure!(raw.as_ref() == extra, "extra witness changed");
        } else if i >= 2 {
            ensure!(raw.is_empty(), "continuation must be empty");
        } else {
            let seal = raw.last_chunk::<65>().context("missing seal")?;
            ensure!(raw.as_ref() == layout((i == 1).then_some(msg), seal), "signed layout changed");
        }
    }
    Ok(())
}

struct Failure<'a> {
    label: &'static str,
    change: Change,
    stale: Option<usize>,
    source: &'static str,
    code: &'a str,
    exit: i64,
}

fn controls(codes: &[String], arm: Arm, step: Step) -> [Failure<'_>; 5] {
    let source = if step == Step::Mint { "Outputs[1].Type" } else { "Inputs[1].Type" };
    let token = &codes[arm.token];
    let rust = arm.token == 4;
    let bad = match step {
        Step::Mint => 12,
        Step::Transfer => 13,
        Step::Burn => 12,
    };
    [
        Failure {
            label: "stale first signer",
            change: Change::Info,
            stale: Some(0),
            source: "Inputs[0].Lock",
            code: &codes[1],
            exit: 5,
        },
        Failure {
            label: "stale second signer",
            change: Change::Info,
            stale: Some(1),
            source: "Inputs[1].Lock",
            code: &codes[1],
            exit: 5,
        },
        Failure {
            label: "wrong receipt action",
            change: Change::Demo,
            stale: None,
            source: if step == Step::Burn { "Inputs[0].Type" } else { "Outputs[0].Type" },
            code: &codes[arm.demo],
            exit: 5,
        },
        Failure {
            label: "wrong Spore claim",
            change: Change::Token,
            stale: None,
            source,
            code: token,
            exit: if rust {
                bad
            } else if step == Step::Burn {
                38
            } else {
                5
            },
        },
        Failure {
            label: "empty Spore slot",
            change: Change::Empty,
            stale: None,
            source,
            code: token,
            exit: if rust { 8 } else { 5 },
        },
    ]
}

pub fn run(net: &CkbDevnet, deployment: &Value, base: &str, codes: &[String], keys: &[SecretKey; 2], arm: Arm) -> Result<Value> {
    let plan = Plan::new(deployment, base, codes, arm)?;
    let mut rows = json!({});
    for step in Step::ALL {
        let previous = match step {
            Step::Mint => deployment,
            Step::Transfer => &rows["mint"]["commit"],
            Step::Burn => &rows["transfer"]["commit"],
        };
        let sources = step.sources(previous, arm);
        let body = plan.body(step, &sources)?;
        let signers = if step == Step::Burn { [(0, &keys[1]), (1, &keys[0])] } else { [(0, &keys[0]), (1, &keys[1])] };
        let (msg, extra) = plan.messages(step, Change::None)?;
        let placeholder = layout(Some(&msg), &[0; 65]);
        let proposals = [
            Claim { absolute: 1, order: Order::MessageFirst, writer: true, raw: &placeholder },
            Claim { absolute: sources.len(), order: Order::SealFirst, writer: true, raw: &extra },
        ];
        review_layout(sources.len(), &msg, &extra, &proposals)?;
        let signed = |change: Change| -> Result<Value> {
            let (m, e) = plan.messages(step, change)?;
            let mut tx = body.clone();
            sign(&mut tx, &sources, &signers, Some((1, &m)), &e)?;
            Ok(tx)
        };
        let valid = signed(Change::None)?;
        review_signed(&valid, &msg, &extra)?;
        // A re-signed control changes only script_info_hash and the two seals.
        let renewed = signed(Change::Info)?;
        let positive = net.dry_run(&renewed)?;
        let mut rejected = vec![];
        for case in controls(codes, arm, step) {
            let mut tx = signed(case.change)?;
            if let Some(i) = case.stale {
                tx["witnesses"][i] = valid["witnesses"][i].clone();
            }
            let result = net
                .dry_run_rejects(&tx, case.label, Some(case.source), Some(case.code), Some(case.exit))
                .with_context(|| format!("{} {:?} {}", arm.name, step, case.label))?;
            rejected.push(json!({"tx":tx,"result":result}));
        }
        let committed = commit(net, &valid, &format!("{} joint {}", arm.name, step.name()))?;
        rows[step.name()] = json!({"commit":committed,"resigned":{"tx":renewed,"result":positive},"rejected":rejected});
    }
    Ok(rows)
}

#[cfg(test)]
mod replay;
