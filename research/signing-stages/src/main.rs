// SPDX-License-Identifier: MIT
//! A disposable local integration chain or exact replay of public receipts.
use anyhow::{Context, Result, bail, ensure};
use cellscript_ckb_adapter::ProtocolBundleReadyToSignEvidence as Preparation;
use cellscript_tools::ckb_devnet::*;
use ckb_testtool::context::Context as Vm;
use ckb_types::{bytes::Bytes, core::TransactionView, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

mod bundle;
#[path = "../../../node/src/chain.rs"]
mod chain;
#[cfg(feature = "cpc")]
mod cpc;
mod groups;
mod session;
use bundle::Build;
use chain::*;

const LAB: &str = "research/signing-stages";
const CHAIN: &str = "ckb_integration_test";
const BASE: &str = "0xf45444cf5da12e571a468cb521b52ba1e0b79adfb1ca7b42ab925b0c5dc6fc7e";
const GENESIS: &str = "0xb1308c5915db1ae2ed1511f83daf95224bbdef11e226d7054b5720b9efee90d5";
const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
const AUTH: &str = "0x24cbc0576afd0bb1e73871363d4724d5a09f428c16090a0f2cb71de6a4221372";
const UNIT: u64 = 1_000 * SHANNONS;
const MAX: u64 = 100_000_000;
enum Source<'a> {
    Live(&'a [SecretKey]),
    Saved(TransactionView),
}

fn rpc(tx: &TransactionView) -> Result<Value> {
    Ok(serde_json::to_value(ckb_jsonrpc_types::Transaction::from(tx.data()))?)
}
fn view(tx: &Value) -> Result<TransactionView> {
    let packed: packed::Transaction = serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone())?.into();
    Ok(packed.into_view())
}
fn wallet(owner: &[u8; 32]) -> Value {
    json!({"hash_type":"data","code_hash":SECP,"args":hex0x(&owner[..20])})
}
fn dep(hash: &str, i: u64) -> Value {
    json!({"out_point":out_point(hash,i),"dep_type":"code"})
}
fn insert(ctx: &mut Vm, receipt: &Value) -> Result<()> {
    let tx = view(&receipt["tx"])?;
    ensure!(receipt["status"]["status"] == "committed" && receipt["tx_hash"] == hex0x(tx.hash().as_slice()));
    for (i, (output, data)) in tx.outputs_with_data_iter().enumerate() {
        ctx.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), i as u32), output, data);
    }
    Ok(())
}
fn deploy(net: &mut CkbDevnet, codes: [&[u8]; 2], owners: &[[u8; 32]]) -> Result<Value> {
    let miner = always_success_lock("0x");
    let mut capacity = 2 * UNIT;
    let mut outputs = vec![];
    let mut data = vec![];
    for code in codes {
        let cap = (code.len() as u64 + 100) * SHANNONS;
        capacity += cap;
        outputs.push(output(cap, &miner));
        data.push(hex0x(code));
    }
    for owner in &owners[..2] {
        outputs.push(output(UNIT, &wallet(owner)));
        data.push("0x".into());
    }
    let funding = net.collect_spendable(capacity + UNIT)?;
    let inputs = funding_cells(&funding);
    outputs.push(output(funding["total_capacity"].as_u64().context("funding")? - capacity, &miner));
    data.push("0x".into());
    let tx = transaction(inputs, outputs, data, vec![always_success_dep(BASE)], vec!["0x".into(); inputs.len()], vec![])?;
    commit(net, &tx, "deploy")
}

#[cfg(not(feature = "cpc"))]
fn unsigned(build: &Build, deploy: &Value, parent: &Value, ty: &Value, owners: &[[u8; 32]], mint: bool) -> Result<TransactionView> {
    let id = committed_transaction_hash(deploy)?;
    let deps = vec![dep(BASE, 1), dep(BASE, 3), dep(id, 0), dep(id, 1)];
    let mut out = output(UNIT, &wallet(&owners[0]));
    let (inputs, outputs) = if mint {
        out["type"] = ty.clone();
        (vec![input(parent, 2), input(parent, 3)], vec![out, output(UNIT, &wallet(&owners[1]))])
    } else {
        (vec![input(parent, 0)], vec![out])
    };
    let entry = build.entry(ty, mint)?;
    let witnesses = (0..owners.len())
        .map(|i| {
            let w = packed::WitnessArgs::new_builder()
                .lock(Some(Bytes::from(vec![0; 65])).pack())
                .input_type((i == 0).then(|| Bytes::from(entry.clone())).pack())
                .build();
            hex0x(w.as_slice())
        })
        .collect();
    view(&transaction(&inputs, outputs, vec!["0x".into(); inputs.len()], deps, witnesses, vec![])?)
}
fn check_live(net: &CkbDevnet, ctx: &Vm, tx: &TransactionView) -> Result<()> {
    for point in tx.inputs().into_iter().map(|i| i.previous_output()).chain(tx.cell_deps().into_iter().map(|dep| dep.out_point())) {
        let cell = net.wait_live_cell(&hex0x(point.tx_hash().as_slice()), u64::from(u32::from(point.index())))?;
        let (out, data) = ctx.get_cell(&point).context("resolved cell")?;
        ensure!(cell["cell"]["data"]["content"] == hex0x(&data));
        if hex0x(point.tx_hash().as_slice()) != BASE {
            ensure!(cell["cell"]["output"] == serde_json::to_value(ckb_jsonrpc_types::CellOutput::from(out))?);
        }
    }
    Ok(())
}
fn start(dir: &Path) -> Result<CkbDevnet> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let rev = include_str!("../../../node/ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &rev[..7])), "{version}");
    let mut net = CkbDevnet::new(repo, binary, dir.to_path_buf())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    ensure!(genesis["header"]["hash"] == GENESIS && genesis["transactions"][0]["hash"] == BASE, "unexpected genesis");
    Ok(net)
}
fn main() -> Result<()> {
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let build = Build::compile(dir.join("bundle"), if cfg!(feature = "cpc") { "cpc" } else { "approval" })?;
    let auth = fs::read(std::env::var("AUTH_BIN")?)?;
    ensure!(ckb_hash_hex(&auth) == AUTH);
    let mut ctx = Vm::default();
    for (index, filename) in [(1, "secp256k1_blake160_sighash_all"), (3, "secp256k1_data")] {
        let bytes = ckb_system_scripts::BUNDLED_CELL.get(&format!("specs/cells/{filename}"))?.into_owned();
        if index == 1 {
            ensure!(ckb_hash_hex(&bytes) == SECP);
        }
        ctx.create_cell_with_out_point(
            packed::OutPoint::new(packed::Byte32::from_slice(&decode_hex(BASE)?)?, index),
            packed::CellOutput::default(),
            Bytes::from(bytes),
        );
    }
    #[cfg(feature = "cpc")]
    {
        cpc::run(dir, build, ctx, auth)
    }
    #[cfg(not(feature = "cpc"))]
    {
        approval(dir, build, ctx, auth)
    }
}

#[cfg(not(feature = "cpc"))]
fn approval(dir: PathBuf, build: Build, mut ctx: Vm, auth: Vec<u8>) -> Result<()> {
    let mut keys = vec![];
    let mut node = None;
    let mut archive: Value;
    let owners: Vec<[u8; 32]>;
    if let Some(path) = std::env::args().nth(1) {
        archive = serde_json::from_slice(&fs::read(path)?)?;
        owners = serde_json::from_value(archive["owners"].clone())?;
        ensure!(archive["compiler"] == include_str!("../compiler.rev").trim() && archive["elf"] == ckb_hash_hex(&build.elf));
        for (i, code) in [&auth, &build.elf].into_iter().enumerate() {
            ensure!(archive["deployment"]["tx"]["outputs_data"][i] == Value::Null);
            archive["deployment"]["tx"]["outputs_data"][i] = json!(hex0x(code));
        }
    } else {
        for _ in 0..3 {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes)?;
            keys.push(SecretKey::from_byte_array(&bytes)?);
        }
        owners = keys.iter().map(|key| ckb_hash(&key.public_key(&Secp256k1::new()).serialize())).collect();
        let mut net = start(&dir)?;
        let deployment = deploy(&mut net, [&auth, &build.elf], &owners)?;
        archive = json!({"compiler":include_str!("../compiler.rev").trim(),"elf":ckb_hash_hex(&build.elf),"elf_bytes":build.elf.len(),
            "genesis":GENESIS,"owners":owners,"deployment":deployment});
        node = Some(net);
    }
    ensure!(owners.len() == 3 && owners.iter().map(|k| &k[..20]).collect::<std::collections::BTreeSet<_>>().len() == 3);
    ensure!(archive["genesis"] == GENESIS && archive["elf_bytes"] == build.elf.len());
    let deployment = archive["deployment"].clone();
    insert(&mut ctx, &deployment)?;
    let ty = json!({"code_hash":ckb_hash_hex(&build.elf),"hash_type":"data2","args":hex0x(&[&owners[2][..20],&[0;12]].concat())});
    let mut parent = deployment.clone();
    for name in ["mint", "burn"] {
        let mint = name == "mint";
        let participants = if mint { &owners[..] } else { &owners[..1] };
        let tx = unsigned(&build, &deployment, &parent, &ty, participants, mint)?;
        if let Some(net) = &node {
            check_live(net, &ctx, &tx)?;
        }
        let preps: Vec<_> = build.prepare(&ctx, &parent, &tx, &ty, mint)?.into_iter().map(|(p, _)| p).collect();
        let source = if node.is_some() { Source::Live(&keys) } else { Source::Saved(view(&archive[name]["tx"])?) };
        let (signed, logs) = session::run(&tx, &ctx, participants, &ty, &build, &preps, &source)?;
        let measured = ctx.verify_tx(&signed, MAX)?;
        archive["groups"][name] = groups::measure(&ctx, &signed, &ty, measured, usize::from(mint))?;
        let exact = rpc(&signed)?;
        if mint {
            fs::write(
                dir.join("vector.json"),
                serde_json::to_vec(&json!({"packed":hex::encode(signed.data().as_slice()),
                "length":signed.data().raw().as_slice().len(),"digest":logs[0]["digests"][0],
                "script":hex::encode(script(&ty)?.calc_script_hash().as_slice()),"entry":hex::encode(build.entry(&ty,true)?)}))?,
            )?;
        }
        for (label, candidate) in session::controls(&signed, &source, &archive)? {
            let (location, code) = match label {
                "wrong approver" => ("Outputs[0].Type", ckb_hash_hex(&build.elf)),
                "unsigned peer" | "stale peer" => ("Inputs[1].Lock", SECP.into()),
                _ => ("Inputs[0].Lock", SECP.into()),
            };
            let reason = ctx.verify_tx(&candidate, MAX).expect_err("invalid control accepted").to_string();
            ensure!(reason.contains(location) && reason.contains(&code[2..]), "{label} {reason}");
            let exit = reason.split_once("error code ").context("VM exit")?.1.split_whitespace().next().unwrap().parse::<i64>()?;
            let result = json!({"location":location,"code":code,"exit":exit});
            if let Some(net) = &node {
                let bad = rpc(&candidate)?;
                net.dry_run_rejects(&bad, label, Some(location), Some(&code), Some(exit))?;
                if label == "wrong approver" {
                    archive["wrong_approver"] = bad;
                }
                archive["controls"][name][label] = result;
            } else {
                ensure!(archive["controls"][name][label] == result);
            }
        }
        if let Some(net) = &node {
            archive[name] = commit(net, &exact, name)?;
            archive[name]["sessions"] = logs.clone();
        }
        ensure!(archive[name]["tx"] == exact && archive[name]["sessions"] == logs);
        ensure!(archive[name]["cycles"] == format!("0x{measured:x}"));
        eprintln!("{name} {measured} cycles");
        parent = archive[name].clone();
        insert(&mut ctx, &parent)?;
    }
    for i in 0..2 {
        archive["deployment"]["tx"]["outputs_data"][i] = Value::Null;
    }
    fs::write(dir.join("receipt.json"), serde_json::to_string_pretty(&archive)? + "\n")?;
    Ok(())
}
