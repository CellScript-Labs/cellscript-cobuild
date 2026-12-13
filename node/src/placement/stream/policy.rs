// SPDX-License-Identifier: MIT
//! Burn one receipt and mint its successor at the same physical index.
use super::*;

pub const FILES: [&str; 2] = [crate::FILES[0], "target/policy/build/main.elf"];
const STEPS: [&str; 3] = ["mint", "rotate", "burn"];

fn entry(before: &Value, after: &Value) -> Result<Vec<u8>> {
    let addr = |ty: &Value| -> Result<String> {
        if ty.is_null() { Ok(String::new()) } else { Ok(hex0x(script(ty)?.calc_script_hash().as_slice())) }
    };
    let active = if before.is_null() { after } else { before };
    let code = active["code_hash"].as_str().context("policy deployment")?;
    for ty in [before, after].into_iter().filter(|ty| !ty.is_null()) {
        ensure!(ty["hash_type"] == "data2" && ty["code_hash"] == code);
    }
    let out = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())
        .args(["research/mixed-bundle/policy/encode.mjs", &addr(before)?, &addr(after)?, code])
        .output()?;
    ensure!(out.status.success(), "policy SDK {}", String::from_utf8_lossy(&out.stderr));
    Ok(out.stdout)
}

fn groups(code: &str) -> [Value; 4] {
    let ty = |args: &str| json!({"code_hash":code,"hash_type":"data2","args":args});
    [Value::Null, ty("0x01"), ty("0x02"), Value::Null]
}

fn personalized() -> bool {
    std::env::var_os("POLICY_PERSONALIZED").is_some()
}

fn commitment(data: &[u8]) -> String {
    if !personalized() {
        return ckb_hash_hex(data);
    }
    let mut digest = [0; 32];
    let mut h = blake2b_ref::Blake2bBuilder::new(32).personal(b"cs-extra-demo-v1").build();
    h.update(data);
    h.finalize(&mut digest);
    hex0x(&digest)
}

fn body(deploy: &Value, base: &str, source: Source<'_>, before: &Value, after: &Value) -> Result<Value> {
    let input = &source.0["tx"]["outputs"][source.1];
    ensure!(input["type"] == *before && input["lock"]["code_hash"] == SECP);
    let digest = commitment(&material());
    if !before.is_null() {
        ensure!(source.0["tx"]["outputs_data"][source.1] == digest);
    }
    let lock = &input["lock"];
    let (next, data) =
        if after.is_null() { (output(UNIT, lock), hex0x(b"spent")) } else { (typed(UNIT, lock, after), digest) };
    let deps = [dep(base, 1), dep(base, 3), dep(committed_transaction_hash(deploy)?, 1)];
    build(&[source], vec![next], vec![data], &deps)
}

fn source<'a>(deploy: &'a Value, rows: &'a Value, i: usize) -> Source<'a> {
    if i == 0 { (deploy, FILES.len()) } else { (&rows[STEPS[i - 1]], 0) }
}

type Refusal = (&'static str, &'static str, i64, Vec<u8>);

fn controls(a: &Value, b: &Value) -> Result<Vec<Refusal>> {
    let mut cases = vec![];
    for (target, at, name, other) in
        [(a, "Inputs[0].Type", "burn", entry(&Value::Null, b)?), (b, "Outputs[0].Type", "mint", entry(a, &Value::Null)?)]
    {
        cases.push((if name == "burn" { "missing burn" } else { "missing mint" }, at, 25, other));
        let mut bytes = entry(a, b)?;
        let hash = script(target)?.calc_script_hash();
        let offset = bytes.windows(32).position(|w| w == hash.as_slice()).context("record key")?;
        // The hash is followed by tag, Bytes length, magic and u32 length.
        bytes[offset + 48] ^= 1;
        cases.push((if name == "burn" { "wrong burn length" } else { "wrong mint length" }, at, 5, bytes));
    }
    Ok(cases)
}

// The absent extra fails both count and size. Removing a keyed record
// additionally fails dispatch for that group before its action can run.
struct Overlap {
    name: &'static str,
    payload: Vec<u8>,
    exits: [i64; 2],
    first: usize,
}

impl Overlap {
    fn expected(&self) -> (&'static str, i64) {
        (["Inputs[0].Type", "Outputs[0].Type"][self.first], self.exits[self.first])
    }
}

fn overlaps(a: &Value, b: &Value, variant: &str) -> Result<Vec<Overlap>> {
    let absent = match variant {
        "inline" | "outside" => 5,
        "shared" => 1,
        _ => bail!("unknown policy variant {variant}"),
    };
    let burn = script(a)?.calc_script_hash();
    let mint = script(b)?.calc_script_hash();
    ensure!(burn != mint);
    let first = usize::from(mint.as_slice() < burn.as_slice());
    Ok(vec![
        Overlap { name: "absent material", payload: entry(a, b)?, exits: [absent, absent], first },
        Overlap { name: "absent material and burn record", payload: entry(&Value::Null, b)?, exits: [25, absent], first },
        Overlap { name: "absent material and mint record", payload: entry(a, &Value::Null)?, exits: [absent, 25], first },
    ])
}

pub fn run(net: &CkbDevnet, deploy: &Value, base: &str, codes: &[String], key: &SecretKey) -> Result<Value> {
    let mut rows = json!({});
    let types = groups(&codes[1]);
    let data = material();
    for (i, step) in STEPS.into_iter().enumerate() {
        let (a, b) = (&types[i], &types[i + 1]);
        let raw = body(deploy, base, source(deploy, &rows, i), a, b)?;
        let sign = |payload: &[u8]| -> Result<Value> {
            let mut signed = raw.clone();
            let first = native_witness(&packed_tx(&raw)?, payload, Some(&data), key)?;
            signed["witnesses"] = json!([hex0x(&first), hex0x(&data)]);
            Ok(signed)
        };
        let valid = sign(&entry(a, b)?)?;
        if step == "rotate" {
            let mut negative = vec![];
            for (name, at, exit, bytes) in controls(a, b)? {
                let tx = sign(&bytes)?;
                let result = net.dry_run_rejects(&tx, name, Some(at), Some(&codes[1]), Some(exit))?;
                negative.push(json!({"first":tx["witnesses"][0],"result":result}));
            }
            rows["controls"] = json!(negative);
            if personalized() {
                let wrong = changed(&data);
                let first = native_witness(&packed_tx(&raw)?, &entry(a, b)?, Some(&wrong), key)?;
                let mut candidate = raw.clone();
                candidate["witnesses"] = json!([hex0x(&first), hex0x(&wrong)]);
                let location = if script(a)?.calc_script_hash().as_slice() < script(b)?.calc_script_hash().as_slice() {
                    "Inputs[0].Type"
                } else {
                    "Outputs[0].Type"
                };
                let rejection = net.dry_run_rejects(&candidate, "signed wrong material", Some(location), Some(&codes[1]), Some(5))?;
                rows["resigned"] = json!({"first":hex0x(&first),"result":rejection});
            }
            if let Some(profile) = std::env::var_os("POLICY_OVERLAP") {
                let variant = profile.to_str().context("policy variant")?;
                let mut samples = vec![];
                for case in overlaps(a, b, variant)? {
                    let mut tx = raw.clone();
                    sign_native(&mut tx, &case.payload, key)?;
                    let (at, exit) = case.expected();
                    let result = net.dry_run_rejects(&tx, case.name, Some(at), Some(&codes[1]), Some(exit))?;
                    samples.push(json!({"first":tx["witnesses"][0],"result":result}));
                }
                rows["overlap"] = json!({"variant":variant,"samples":samples});
            }
            rows["stale"] =
                net.dry_run_rejects(&stale_tail(&valid)?, "stale material", Some("Inputs[0].Lock"), Some(SECP), Some(-31))?;
        }
        rows[step] = commit(net, &valid, &format!("policy {step}"))?;
    }
    Ok(rows)
}

#[cfg(test)]
mod replay;
