// SPDX-License-Identifier: MIT
//! Four independently deployed ways to express a single addressed mint and burn.
use super::*;
use ckb_types::bytes::Bytes;
use lifecycle::{build, dep, typed};

pub mod mixed;
pub mod stream;

pub const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
pub const PROGRAMS: [&str; 6] =
    [FILES[0], FILES[1], FILES[3], FILES[4], "target/artifacts/native.elf", "target/artifacts/extra.elf"];
// Different ELF identities need a separate deployment. Preserve all public pins.
pub const READERS: [&str; 6] = [
    PROGRAMS[0],
    PROGRAMS[1],
    PROGRAMS[2],
    "target/custom-review/receipt.elf",
    "target/mixed-review/receipt.elf",
    "target/extra-review/receipt.elf",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Profile {
    Original,
    Native,
    Extra,
    Custom,
}
use Profile::*;
pub const PROFILES: [Profile; 4] = [Original, Native, Extra, Custom];

impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Original => "original",
            Native => "native",
            Extra => "extra",
            Custom => "custom",
        }
    }
    fn code(self) -> usize {
        match self {
            Original => 2,
            Native => 4,
            Extra => 5,
            Custom => 3,
        }
    }
    fn index(self) -> usize {
        PROGRAMS.len() + self as usize
    }
    pub fn owner(self, legacy: &str, key: &SecretKey) -> Value {
        if self == Native {
            let mut lock = owner(SECP, key);
            lock["hash_type"] = json!("data");
            lock
        } else {
            owner(legacy, key)
        }
    }
    fn target(self, codes: &[String]) -> Value {
        json!({"code_hash":codes[self.code()],"hash_type":"data2","args":"0x01"})
    }
}

const DATA: &[u8] = b"same receipt";
fn body(deploy: &Value, base: &str, codes: &[String], p: Profile, source: Source<'_>, mint: bool) -> Result<Value> {
    let id = committed_transaction_hash(deploy)?;
    let mut deps = if p == Native { vec![dep(base, 1), dep(base, 3)] } else { vec![dep(id, 0), dep(base, 3), dep(id, 1)] };
    deps.push(dep(id, p.code() as u64));
    let lock = &source.0["tx"]["outputs"][source.1]["lock"];
    let out = if mint { typed(UNIT, lock, &p.target(codes)) } else { output(UNIT, lock) };
    build(&[source], vec![out], vec![hex0x(if mint { DATA } else { b"spent" })], &deps)
}

fn payload(ty: &Value, mint: bool) -> Result<Vec<u8>> {
    sdk_payload(ty, mint, "native")
}

fn sdk_payload(ty: &Value, mint: bool, builder: &str) -> Result<Vec<u8>> {
    let target = script(ty)?.calc_script_hash();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let out = Command::new("node")
        .current_dir(root)
        .args(["scripts/entry.mjs", &hex0x(target.as_slice()), if mint { "1" } else { "2" }, builder])
        .output()?;
    ensure!(out.status.success(), "generated SDK: {}", String::from_utf8_lossy(&out.stderr));
    let operation = if mint { 1u32 } else { 2 };
    ensure!(out.stdout == [b"CSARGv1\0".as_slice(), target.as_slice(), &operation.to_le_bytes()].concat());
    Ok(out.stdout)
}

fn args(payload: &[u8], seal: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder()
        .lock(Some(Bytes::copy_from_slice(seal)).pack())
        .input_type(Some(Bytes::copy_from_slice(payload)).pack())
        .build()
        .as_slice()
        .to_vec()
}

fn sign_native(tx: &mut Value, payload: &[u8], key: &SecretKey) -> Result<()> {
    let packed = packed_tx(tx)?;
    ensure!(packed.raw().inputs().len() == 1 && packed.witnesses().is_empty());
    tx["witnesses"] = json!([hex0x(&native_witness(&packed, payload, None, key)?)]);
    Ok(())
}

fn native_witness(tx: &packed::Transaction, payload: &[u8], extra: Option<&[u8]>, key: &SecretKey) -> Result<Vec<u8>> {
    let first = args(payload, &[0; 65]);
    let mut message = tx.calc_tx_hash().as_slice().to_vec();
    for field in [Some(first.as_slice()), extra].into_iter().flatten() {
        message.extend_from_slice(&(field.len() as u64).to_le_bytes());
        message.extend_from_slice(field);
    }
    let digest = ckb_hash(&message);
    let (id, seal) = Secp256k1::new().sign_ecdsa_recoverable(&Message::from_digest(digest), key).serialize_compact();
    let sig = [seal.as_slice(), &[i32::from(id) as u8]].concat();
    Ok(args(payload, &sig))
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Valid,
    WrongOperation,
    WrongScope,
}

// Only these four concrete, singleton profiles are checked by this fixture.
// Resolve the physical slot using the spent Cell, even on an output-only mint.
fn preflight(tx: &Value, source: Source<'_>, codes: &[String], mint: bool) -> Result<Profile> {
    ensure!(
        tx["inputs"]
            == json!([{"previous_output":out_point(committed_transaction_hash(source.0)?, source.1 as u64),"since":"0x0"}]),
        "expected the resolved singleton input"
    );
    ensure!(tx["outputs"].as_array().is_some_and(|v| v.len() == 1), "expected one output");
    ensure!(tx["witnesses"] == json!([]), "plan placement before signing");
    let before = &source.0["tx"]["outputs"][source.1];
    let after = &tx["outputs"][0];
    ensure!(before["lock"] == after["lock"], "owner changed");
    let (typed, plain) = if mint { (after, before) } else { (before, after) };
    ensure!(plain["type"].is_null(), "expected a mint or burn");
    singleton_placement(typed, codes, mint)
}

// A proposed output becomes the sole input of its owner's future spend.
// This check only covers the four explicit deployment profiles in this study.
fn singleton_placement(typed: &Value, codes: &[String], mint: bool) -> Result<Profile> {
    let profile = PROFILES.into_iter().find(|p| typed["type"] == p.target(codes)).context("unrecognised Type")?;
    let lock = &typed["lock"];
    let legacy = lock["code_hash"] == codes[1] && lock["hash_type"] == "data2";
    if legacy && profile == Native {
        let head = if mint { "GroupOutput" } else { "GroupInput" };
        bail!(
            "Witness[0] conflict: Co-Build Lock requires a raw seal, {head}[0] Type requires WitnessArgs.input_type. \
               Select a compatible Type before minting or reject this combination."
        );
    }
    let secp = lock["code_hash"] == SECP && lock["hash_type"] == "data";
    ensure!(if profile == Native { secp } else { legacy }, "unsupported Lock and Type combination");
    Ok(profile)
}

fn signed(
    body: &Value,
    src: Source<'_>,
    p: Profile,
    target: &Value,
    mint: bool,
    change: Change,
    key: &SecretKey,
) -> Result<Value> {
    let mut tx = body.clone();
    let intended = mint != (change == Change::WrongOperation);
    if p == Original || p == Custom {
        let msg = message(&[(target, if intended { b"MINT" } else { b"BURN" })])?;
        sign(&mut tx, &[src], &[(0, key)], Some((0, &msg)), lifecycle::EXTRA)?;
    } else {
        let mut bytes = payload(target, intended)?;
        if change == Change::WrongScope {
            bytes[8] ^= 1;
        }
        if p == Native {
            sign_native(&mut tx, &bytes, key)?;
        } else {
            sign(&mut tx, &[src], &[(0, key)], None, &bytes)?;
        }
    }
    Ok(tx)
}

fn stale(valid: &Value, p: Profile) -> Result<Value> {
    let mut tx = valid.clone();
    // Edit only the covered action or extra. Leave the original signature in place.
    let i = usize::from(p != Native);
    let mut bytes = decode_hex(tx["witnesses"][i].as_str().context("witness")?)?;
    *bytes.last_mut().context("signed byte")? ^= 1;
    tx["witnesses"][i] = json!(hex0x(&bytes));
    Ok(tx)
}

pub fn run(net: &CkbDevnet, deploy: &Value, base: &str, codes: &[String], key: &SecretKey, p: Profile) -> Result<Value> {
    let mut rows = json!({});
    for (step, mint) in [("mint", true), ("burn", false)] {
        let source = if mint { (deploy, p.index()) } else { (&rows["mint"]["commit"], 0) };
        let body = body(deploy, base, codes, p, source, mint)?;
        ensure!(preflight(&body, source, codes, mint)? == p, "unexpected placement profile");
        let target = p.target(codes);
        let build = |change| signed(&body, source, p, &target, mint, change, key);
        let valid = build(Change::Valid)?;
        let mut cases = vec![];
        let mut reject = |label: &str, tx: Value, place: &str, code: &str, exit: i64| -> Result<()> {
            let result = net
                .dry_run_rejects(&tx, label, Some(place), Some(code), Some(exit))
                .with_context(|| format!("{} {step} {label}", p.name()))?;
            cases.push(json!({"tx":tx,"result":result}));
            Ok(())
        };
        let at = if mint { "Outputs[0].Type" } else { "Inputs[0].Type" };
        reject("opposite action", build(Change::WrongOperation)?, at, &codes[p.code()], 5)?;
        let (lock, exit) = if p == Native { (SECP, -31) } else { (codes[1].as_str(), 5) };
        reject("stale signature", stale(&valid, p)?, "Inputs[0].Lock", lock, exit)?;
        if matches!(p, Native | Extra) {
            reject("different Type", build(Change::WrongScope)?, at, &codes[p.code()], 5)?;
        }
        if p == Extra && mint {
            let mut collision = body.clone();
            collision["outputs"][0]["type"] = Native.target(codes);
            collision["cell_deps"][3] = dep(committed_transaction_hash(deploy)?, Native.code() as u64);
            let err = preflight(&collision, source, codes, mint).err().context("missed collision")?;
            ensure!(err.to_string().starts_with("Witness[0] conflict:"), "{err}");
            // Dedicated negative control. Only dry-run the incompatible layout.
            sign(&mut collision, &[source], &[(0, key)], None, &payload(&Native.target(codes), mint)?)?;
            reject("raw seal occupies native entry slot", collision, at, &codes[Native.code()], 25)?;
        }
        let committed = commit(net, &valid, &format!("{} {step}", p.name()))?;
        rows[step] = json!({"commit":committed,"rejected":cases});
    }
    Ok(rows)
}

#[cfg(test)]
pub(crate) mod replay;
