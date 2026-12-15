//! Disposable, local-only replay. Never opens a wallet or a remote RPC endpoint.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

mod chain;
#[cfg(feature = "joint")]
mod framing;
#[cfg(feature = "joint")]
mod joint;
mod lifecycle;
mod placement;
#[cfg(test)]
mod receipts;
#[cfg(feature = "joint")]
#[path = "../../.deps/cellscript-spore/src/wire.rs"]
mod spore;
#[cfg(test)]
mod verify;
mod wire;
use chain::*;
use wire::*;

type Source<'a> = (&'a Value, usize);

const FILES: [&str; 5] = [
    ".deps/cobuild/build/auth",
    "target/lock.elf",
    "target/otx-lock.elf",
    "target/upstream.elf",
    "target/artifacts/message.elf",
];
const LOCK_FILES: [&str; 8] = [
    FILES[0],
    FILES[1],
    FILES[2],
    FILES[3],
    FILES[4],
    "target/artifacts/ordinary.elf",
    "target/artifacts/segment.elf",
    "target/transcript-auth",
];
const SECP_DATA: &str = ".deps/cobuild/build/secp256k1_data_20210801";
const UNIT: u64 = 1000 * SHANNONS;
const AUTH: &str = "0x9017dadb5493e6317da3bab8a1456851d45043ff701d6455a03abdabcad99e3e";

fn key() -> Result<SecretKey> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)?;
    Ok(SecretKey::from_byte_array(&bytes)?)
}

fn owner(hash: &str, key: &SecretKey) -> Value {
    let public = key.public_key(&Secp256k1::new()).serialize();
    json!({"code_hash":hash,"hash_type":"data2","args":hex0x(&ckb_hash(&public)[..20])})
}

fn load_programs(root: &Path, paths: &[&str]) -> Result<Vec<Vec<u8>>> {
    let files = paths.iter().map(|file| fs::read(root.join(file))).collect::<std::io::Result<Vec<_>>>()?;
    ensure!(ckb_hash_hex(&files[0]) == AUTH);
    Ok(files)
}

fn deploy(
    net: &mut CkbDevnet,
    base: &str,
    files: &[Vec<u8>],
    keys: &[SecretKey; 2],
    legs: usize,
    profiles: &[placement::Profile],
    replace_locks: bool,
) -> Result<Value> {
    let mut outputs = vec![];
    let mut data = vec![];
    let mut capacity = 0;
    let miner = always_success_lock("0x");
    for code in files {
        let cap = (code.len() as u64 + 100) * SHANNONS;
        outputs.push(output(cap, &miner));
        data.push(hex0x(code));
        capacity += cap;
    }
    let hash = ckb_hash_hex(&files[1]);
    // Each leg has disjoint funding with the same locks, amounts and input data.
    for leg in 0..legs {
        let owner_hash = if replace_locks && leg == 1 {
            ckb_hash_hex(&files[5])
        } else {
            hash.clone()
        };
        for (i, tag) in [(0, b"a".as_slice()), (1, b"b"), (0, b"more")] {
            outputs.push(output(UNIT, &owner(&owner_hash, &keys[i])));
            data.push(hex0x(tag));
            capacity += UNIT;
        }
    }
    for profile in profiles {
        outputs.push(output(UNIT, &profile.owner(&hash, &keys[0])));
        data.push(hex0x(b"seed"));
        capacity += UNIT;
    }
    let funding = net.collect_spendable(capacity + UNIT)?;
    let inputs = funding_cells(&funding);
    outputs.push(output(funding["total_capacity"].as_u64().context("total")? - capacity, &miner));
    data.push("0x".into());
    let setup = transaction(inputs, outputs, data, vec![always_success_dep(base)], vec!["0x".into(); inputs.len()], vec![])?;
    commit(net, &setup, "deploy and fund independent cases")
}

fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let (paths, legs, filename) = match args.as_slice() {
        [flag] if flag == "--policy" => (placement::stream::policy::FILES.as_slice(), 0, "policy.json"),
        [flag] if flag == "--locks" => (LOCK_FILES.as_slice(), 2, "locks.json"),
        [] => (FILES.as_slice(), 2, "signed.json"),
        [flag] if flag == "--stream-reviewed" => (placement::stream::REVIEWED.as_slice(), 0, "stream-reviewed.json"),
        [flag] if flag == "--stream" => (placement::stream::PROGRAMS.as_slice(), 0, "stream.json"),
        [flag] if flag == "--mixed" => (placement::PROGRAMS.as_slice(), 0, "mixed.json"),
        [flag] if flag == "--readers" => (placement::READERS.as_slice(), 0, "readers.json"),
        [flag] if flag == "--placement" => (placement::PROGRAMS.as_slice(), 0, "placement.json"),
        #[cfg(feature = "joint")]
        [flag] if flag == "--joint" => (joint::PROGRAMS.as_slice(), joint::ARMS.len(), "joint.json"),
        _ => bail!("unexpected arguments"),
    };
    let files = load_programs(Path::new("."), paths)?;
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let revision = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &revision[..7])), "unexpected CKB version {version}");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let cellbase = &genesis["transactions"][0];
    let base = cellbase["hash"].as_str().context("genesis cellbase hash")?;
    let secp = fs::read(SECP_DATA)?;
    ensure!(decode_hex(cellbase["outputs_data"][3].as_str().context("genesis secp data")?)? == secp);
    let keys = [key()?, key()?];
    ensure!(keys[0] != keys[1]);
    let compare = matches!(filename, "placement.json" | "mixed.json" | "readers.json");
    let profiles: &[placement::Profile] = if filename == "policy.json" {
        &[placement::Profile::Native]
    } else if matches!(filename, "stream.json" | "stream-reviewed.json") {
        &placement::stream::PROFILES
    } else if compare {
        &placement::PROFILES
    } else {
        &[]
    };
    if !profiles.is_empty() {
        ensure!(ckb_hash_hex(&decode_hex(cellbase["outputs_data"][1].as_str().context("secp code")?)?) == placement::SECP);
    }
    let mut deployment = deploy(&mut net, base, &files, &keys, legs, profiles, filename == "locks.json")?;
    let codes: Vec<_> = files.iter().map(|f| ckb_hash_hex(f)).collect();
    let mut runs = serde_json::Map::new();
    if args.is_empty() || filename == "locks.json" {
        for (name, translated) in [("original", false), ("cellscript", true)] {
            runs.insert(name.into(), lifecycle::run(&net, &deployment, base, &codes, &keys, translated)?);
        }
    }
    #[cfg(feature = "joint")]
    if filename == "joint.json" {
        for arm in joint::ARMS {
            runs.insert(arm.name.into(), joint::run(&net, &deployment, base, &codes, &keys, arm)?);
        }
    }
    if filename == "policy.json" {
        runs.insert("policy".into(), placement::stream::policy::run(&net, &deployment, base, &codes, &keys[0])?);
    } else if matches!(filename, "stream.json" | "stream-reviewed.json") {
        runs.insert("stream".into(), placement::stream::run(&net, &deployment, base, &codes, &keys[0])?);
    } else if filename == "mixed.json" {
        runs.insert("mixed".into(), placement::mixed::run(&net, &deployment, base, &codes, &keys)?);
    } else if compare {
        for profile in placement::PROFILES {
            runs.insert(profile.name().into(), placement::run(&net, &deployment, base, &codes, &keys[0], profile)?);
        }
    }
    // Restore the code cells from their pins during offline replay.
    for i in 0..paths.len() {
        deployment["tx"]["outputs_data"][i] = Value::Null;
    }
    let mut report = json!({"revision":revision,"ckb":version.trim(),"binary_sha256":sha256_hex(&fs::read(binary)?),
        "genesis":genesis["header"]["hash"],"cellbase":base,"secp_data_sha256":sha256_hex(&secp),
        "files":paths,"code_hashes":codes,"sha256":files.iter().map(|f|sha256_hex(f)).collect::<Vec<_>>(),
        "deployment":deployment});
    report.as_object_mut().context("report")?.extend(runs);
    fs::write(dir.join(filename), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}
