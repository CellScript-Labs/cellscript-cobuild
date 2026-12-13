// SPDX-License-Identifier: MIT
//! The owner spends one input alone. No other party supplies an entry slot.
use super::*;

pub mod policy;

pub const PROGRAMS: [&str; 4] = [FILES[0], FILES[1], "target/artifacts/stream.elf", "target/artifacts/stream-extra.elf"];
pub const REVIEWED: [&str; 4] =
    [FILES[0], FILES[1], "target/stream-native-review/receipt.elf", "target/stream-extra-review/receipt.elf"];
pub const PROFILES: [Profile; 2] = [Native, Extra];

fn material() -> Vec<u8> {
    (0..8193).map(|i| ((i * 71 + i / 257 + 19) % 256) as u8).collect()
}

struct Plan<'a> {
    deploy: &'a Value,
    base: &'a str,
    profile: Profile,
    ty: Value,
    index: usize,
}

impl<'a> Plan<'a> {
    fn new(deploy: &'a Value, base: &'a str, codes: &[String], index: usize) -> Self {
        let ty = json!({"code_hash":codes[2 + index],"hash_type":"data2","args":"0x01"});
        Self { deploy, base, profile: PROFILES[index], ty, index }
    }

    fn source(&self) -> Source<'a> {
        (self.deploy, PROGRAMS.len() + self.index)
    }

    fn body(&self, source: Source<'_>, mint: bool) -> Result<Value> {
        let id = committed_transaction_hash(self.deploy)?;
        let mut deps = if self.profile == Native {
            vec![dep(self.base, 1), dep(self.base, 3)]
        } else {
            vec![dep(id, 0), dep(self.base, 3), dep(id, 1)]
        };
        deps.push(dep(id, (2 + self.index) as u64));
        let input = &source.0["tx"]["outputs"][source.1];
        let lock = &input["lock"];
        let digest = ckb_hash_hex(&material());
        let (cell, data) = if mint {
            ensure!(input["type"].is_null());
            (typed(UNIT, lock, &self.ty), digest)
        } else {
            ensure!(input["type"] == self.ty && source.0["tx"]["outputs_data"][source.1] == digest);
            (output(UNIT, lock), hex0x(b"spent"))
        };
        build(&[source], vec![cell], vec![data], &deps)
    }

    fn sign(&self, body: &Value, source: Source<'_>, entry: &[u8], extra: &[u8], key: &SecretKey) -> Result<Value> {
        let mut tx = body.clone();
        if self.profile == Native {
            let first = native_witness(&packed_tx(body)?, entry, Some(extra), key)?;
            tx["witnesses"] = json!([hex0x(&first), hex0x(extra)]);
        } else {
            sign_extras(&mut tx, &[source], &[(0, key)], None, &[entry, extra])?;
        }
        Ok(tx)
    }
}

fn changed(data: &[u8]) -> Vec<u8> {
    let mut other = data.to_vec();
    other[8192] ^= 1;
    other
}

fn stale_tail(valid: &Value) -> Result<Value> {
    let mut tx = valid.clone();
    let tail = tx["witnesses"].as_array_mut().context("witnesses")?.last_mut().context("material")?;
    ensure!(*tail == hex0x(&material()));
    *tail = json!(hex0x(&changed(&material())));
    Ok(tx)
}

pub fn run(net: &CkbDevnet, deploy: &Value, base: &str, codes: &[String], key: &SecretKey) -> Result<Value> {
    let mut result = json!({});
    let data = material();
    for index in 0..PROFILES.len() {
        let plan = Plan::new(deploy, base, codes, index);
        let name = plan.profile.name();
        let native = plan.profile == Native;
        for (step, mint) in [("mint", true), ("burn", false)] {
            let source = if mint { plan.source() } else { (&result[name]["mint"]["commit"], 0) };
            let body = plan.body(source, mint)?;
            let entry = sdk_payload(&plan.ty, mint, "stream")?;
            let signed = |a: &[u8], b: &[u8]| plan.sign(&body, source, a, b, key);
            let valid = signed(&entry, &data)?;
            let mut controls = vec![];
            let mut reject = |label: &str, tx: Value, lock: bool, exit: i64| -> Result<()> {
                let at = if lock {
                    "Inputs[0].Lock"
                } else if mint {
                    "Outputs[0].Type"
                } else {
                    "Inputs[0].Type"
                };
                let code = if !lock {
                    &codes[index + 2]
                } else if native {
                    SECP
                } else {
                    &codes[1]
                };
                let observation = net
                    .dry_run_rejects(&tx, label, Some(at), Some(code), Some(exit))
                    .with_context(|| format!("{name} {step} {label}"))?;
                // Every case has the exact same raw transaction. Keep the seal and regenerate the other fields on replay.
                controls.push(json!({"first":tx["witnesses"][0], "result":observation}));
                Ok(())
            };
            reject("stale tail", stale_tail(&valid)?, true, if native { -31 } else { 5 })?;
            reject("signed different tail", signed(&entry, &changed(&data))?, false, 5)?;
            reject("signed oversized material", signed(&entry, &[data.as_slice(), &[0]].concat())?, false, 68)?;
            reject("signed reversed fields", signed(&data, &entry)?, false, if native { 25 } else { 5 })?;
            let confirmed = commit(net, &valid, &format!("stream {name} {step}"))?;
            result[name][step] = json!({"commit":confirmed,"controls":controls});
        }
    }
    Ok(result)
}

#[cfg(test)]
mod replay;
