// SPDX-License-Identifier: MIT
//! Two owners, one Type group and an unchanged raw Co-Build Lock.
use super::*;

const PART: u64 = 400 * SHANNONS;
struct Plan<'a> {
    deployment: &'a Value,
    base: &'a str,
    old: Value,
    standard: Value,
    ty: Value,
}

fn output_entry(payload: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder().input_type(Some(Bytes::copy_from_slice(payload)).pack()).build().as_slice().to_vec()
}

impl Plan<'_> {
    fn issue(&self) -> Result<Value> {
        let id = committed_transaction_hash(self.deployment)?;
        build(
            &[(self.deployment, Extra.index())],
            vec![output(UNIT - 2 * PART, &self.old), typed(PART, &self.standard, &self.ty), typed(PART, &self.old, &self.ty)],
            vec![hex0x(b"change"), hex0x(DATA), hex0x(DATA)],
            &[dep(id, 0), dep(self.base, 3), dep(id, 1), dep(id, Native.code() as u64)],
        )
    }

    fn redeem(&self, sources: &[Source<'_>]) -> Result<Value> {
        let id = committed_transaction_hash(self.deployment)?;
        build(
            sources,
            vec![output(PART, &self.standard), output(PART, &self.old)],
            vec![hex0x(b"spent"), hex0x(b"spent")],
            &[dep(id, 0), dep(self.base, 3), dep(id, 1), dep(id, Native.code() as u64), dep(self.base, 1)],
        )
    }

    // For this pair of singleton Locks the standard group owns a table
    // and the old group owns an entire raw slot. Resolve both before signing.
    fn positions(&self, sources: &[Source<'_>], tx: &Value) -> Result<(usize, usize)> {
        ensure!(tx["witnesses"] == json!([]));
        let actual = tx["inputs"].as_array().context("inputs")?;
        ensure!(actual.len() == sources.len());
        for (input, (parent, index)) in actual.iter().zip(sources) {
            ensure!(
                input["previous_output"] == out_point(committed_transaction_hash(parent)?, *index as u64),
                "wrong resolved input"
            );
        }
        let inputs: Vec<_> = sources.iter().map(|(s, i)| &s["tx"]["outputs"][*i]).collect();
        let outputs = tx["outputs"].as_array().context("outputs")?;
        let legacy = inputs.iter().position(|v| v["lock"] == self.old).context("old Lock")?;
        let head = inputs
            .iter()
            .position(|v| v["type"] == self.ty)
            .or_else(|| outputs.iter().position(|v| v["type"] == self.ty))
            .context("empty Type group")?;
        ensure!(head != legacy, "Witness[{head}] conflict: raw Co-Build seal and native Type input_type");
        ensure!(
            match sources.len() {
                1 => head == 1 && legacy == 0 && inputs[0]["type"].is_null(),
                2 => head == 0 && legacy == 1 && inputs[head]["lock"] == self.standard && inputs[legacy]["type"] == self.ty,
                _ => false,
            },
            "unreviewed group layout"
        );
        Ok((legacy, head))
    }
}

fn sign_pair(mut body: Value, sources: &[Source<'_>], old: usize, action: &[u8], keys: &[SecretKey; 2]) -> Result<Value> {
    // Each signer commits to the same length-framed extra under its own rules.
    let native = native_witness(&packed_tx(&body)?, action, Some(action), &keys[1])?;
    sign(&mut body, sources, &[(old, &keys[0])], None, action)?;
    body["witnesses"][1 - old] = json!(hex0x(&native));
    Ok(body)
}

fn negative(net: &CkbDevnet, label: &str, tx: Value, place: &str, hash: &str, exit: i64) -> Result<Value> {
    let result = net.dry_run_rejects(&tx, label, Some(place), Some(hash), Some(exit)).with_context(|| label.to_owned())?;
    Ok(json!({"tx":tx, "result":result}))
}

pub fn run(net: &CkbDevnet, deployment: &Value, base: &str, codes: &[String], keys: &[SecretKey; 2]) -> Result<Value> {
    let plan = Plan {
        deployment,
        base,
        old: Extra.owner(&codes[1], &keys[0]),
        standard: Native.owner(&codes[1], &keys[1]),
        ty: Native.target(codes),
    };
    let ty = &codes[Native.code()];
    let mut cases = vec![];
    let mint = payload(&plan.ty, true)?;
    let burn = payload(&plan.ty, false)?;
    let inputs = [(deployment, Extra.index())];
    let mut issue = plan.issue()?;
    let (old, _) = plan.positions(&inputs, &issue)?;
    sign(&mut issue, &inputs, &[(old, &keys[0])], None, &output_entry(&mint))?;
    cases.push(negative(net, "edited mint extra", stale(&issue, Extra)?, "Inputs[0].Lock", &codes[1], 5)?);
    let issued = commit(net, &issue, "mixed mint")?;

    let ordered = [(&issued, 1), (&issued, 2)];
    let body = plan.redeem(&ordered)?;
    let (old, standard) = plan.positions(&ordered, &body)?;
    let valid = sign_pair(body.clone(), &ordered, old, &burn, keys)?;
    let opposite = sign_pair(body, &ordered, old, &mint, keys)?;
    let mut stale_old = valid.clone();
    stale_old["witnesses"][old] = opposite["witnesses"][old].clone();
    let mut stale_standard = valid.clone();
    stale_standard["witnesses"][standard] = opposite["witnesses"][standard].clone();
    cases.push(negative(net, "stale raw seal", stale_old, "Inputs[1].Lock", &codes[1], 5)?);
    cases.push(negative(net, "stale standard seal", stale_standard, "Inputs[0].Lock", SECP, -31)?);
    cases.push(negative(net, "both sign opposite operation", opposite, "Inputs[0].Type", ty, 5)?);

    // Same live inputs in the other order. Both sign again for this dry run.
    let reversed = [ordered[1], ordered[0]];
    let swapped = plan.redeem(&reversed)?;
    let err = plan.positions(&reversed, &swapped).err().context("missed shared input")?;
    ensure!(err.to_string().starts_with("Witness[0] conflict:"));
    let collision = sign_pair(swapped, &reversed, 0, &burn, keys)?;
    cases.push(negative(net, "shared input collision", collision, "Inputs[0].Type", ty, 25)?);
    let redeemed = commit(net, &valid, "mixed burn")?;
    Ok(json!({"issued":issued,"redeemed":redeemed,"standard":plan.standard,"rejected":cases}))
}

#[cfg(test)]
mod replay;
