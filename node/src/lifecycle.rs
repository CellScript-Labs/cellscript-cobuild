//! Sign, execute and check each transition while its inputs are live.
use super::*;

pub const EXTRA: &[u8] = b"additional witness";
pub const FIRST: &[u8] = b"first object";
pub const SECOND: &[u8] = b"second object";

pub fn dep(hash: &str, index: u64) -> Value {
    json!({"out_point":out_point(hash,index),"dep_type":"code"})
}

pub fn typed(cap: u64, lock: &Value, ty: &Value) -> Value {
    let mut cell = output(cap, lock);
    cell["type"] = ty.clone();
    cell
}

pub(super) fn build(sources: &[Source<'_>], outputs: Vec<Value>, data: Vec<String>, deps: &[Value]) -> Result<Value> {
    let inputs = sources.iter().map(|&(receipt, index)| input(receipt, index as u64)).collect::<Vec<_>>();
    transaction(&inputs, outputs, data, deps.to_vec(), vec![], vec![])
}

fn flip(tx: &Value, index: usize, offset: usize) -> Result<Value> {
    let mut changed = tx.clone();
    let mut w = decode_hex(tx["witnesses"][index].as_str().context("witness")?)?;
    w[offset] ^= 1;
    changed["witnesses"][index] = json!(hex0x(&w));
    Ok(changed)
}

pub fn run(
    net: &CkbDevnet,
    deployment: &Value,
    base: &str,
    codes: &[String],
    keys: &[SecretKey; 2],
    translated: bool,
) -> Result<Value> {
    let index = if translated { 4 } else { 3 };
    let start = codes.len() + if translated { 3 } else { 0 };
    let native = translated && codes.len() == LOCK_FILES.len();
    let (ordinary, segment) = if native { (5, 6) } else { (1, 2) };
    let deployed = committed_transaction_hash(deployment)?;
    let mut deps = vec![dep(deployed, 0), dep(base, 3), dep(deployed, ordinary)];
    if native {
        deps.push(dep(deployed, 7));
    }
    let payment_deps = deps.clone();
    deps.push(dep(deployed, index as u64));
    let lock = &codes[ordinary as usize];
    let ty = &codes[index];
    let alice = owner(lock, &keys[0]);
    let bob = owner(lock, &keys[1]);
    let target = |args: &str| json!({"code_hash":ty,"hash_type":"data2","args":args});
    let one = target("0x01");
    let two = target("0x02");
    let groups = [(0, &keys[0]), (1, &keys[1])];
    let mut rejected = vec![];
    let mut reject = |label: &str, tx: Value, source: &str, code: &str| -> Result<()> {
        let result = net.dry_run_rejects(&tx, label, Some(source), Some(code), Some(5))?;
        rejected.push(json!({"result":result,"tx":tx}));
        Ok(())
    };

    // Alice's inputs occupy positions 0 and 2. Bob carries the unique Message at 1.
    let inputs = [(deployment, start), (deployment, start + 1), (deployment, start + 2)];
    let mut mint =
        build(&inputs, vec![typed(2 * UNIT, &alice, &one), output(UNIT, &bob)], vec![hex0x(FIRST), "0x".into()], &deps)?;
    let mint_msg = message(&[(&one, b"MINT")])?;
    sign(&mut mint, &inputs, &groups, Some((1, &mint_msg)), EXTRA)?;
    // Valid layout and length in every negative case. Check the selected Script group and exit.
    reject("first seal", flip(&mint, 0, 16)?, "Inputs[0].Lock", lock)?;
    reject("second seal", flip(&mint, 1, 16 + mint_msg.len() + 4)?, "Inputs[1].Lock", lock)?;
    let mut altered = mint_msg.clone();
    altered[32] ^= 1; // script_info_hash, outside the Type selector and data
    let mut fresh = mint.clone();
    sign(&mut fresh, &inputs, &groups, Some((1, &altered)), EXTRA)?;
    // Refresh Bob's signature too, then restore only Alice's previous seal.
    // This leaves exactly one stale group, independent of scheduling order.
    let stale = |valid: &Value| {
        let mut tx = valid.clone();
        tx["witnesses"][0] = mint["witnesses"][0].clone();
        tx
    };
    reject("signed message", stale(&fresh), "Inputs[0].Lock", lock)?;
    let changed_message = json!({"result":net.dry_run(&fresh)?,"tx":fresh});
    let mut changed_extra = EXTRA.to_vec();
    changed_extra[0] ^= 1;
    sign(&mut fresh, &inputs, &groups, Some((1, &mint_msg)), &changed_extra)?;
    reject("extra witness", stale(&fresh), "Inputs[0].Lock", lock)?;
    let extra_cycles = json!({"result":net.dry_run(&fresh)?,"tx":fresh});
    let mut empty = mint.clone();
    empty["outputs_data"][0] = json!("0x");
    sign(&mut empty, &inputs, &groups, Some((1, &mint_msg)), EXTRA)?;
    reject("empty mint data", empty, "Outputs[0].Type", ty)?;
    let minted = commit(net, &mint, "mint in a second signer's message")?;

    // Two distinct Type groups in a single transaction. Each matches its own Script hash.
    let inputs = [(&minted, 0), (&minted, 1)];
    let mut rotate =
        build(&inputs, vec![output(2 * UNIT, &alice), typed(UNIT, &bob, &two)], vec!["0x".into(), hex0x(SECOND)], &deps)?;
    for (label, a, b, source) in
        [("old action", b"MINT", b"MINT", "Inputs[0].Type"), ("new action", b"BURN", b"BURN", "Outputs[1].Type")]
    {
        let msg = message(&[(&two, b), (&one, a)])?;
        sign(&mut rotate, &inputs, &groups, Some((0, &msg)), EXTRA)?;
        reject(label, rotate.clone(), source, ty)?;
    }
    let rotate_msg = message(&[(&two, b"MINT"), (&one, b"BURN")])?;
    sign(&mut rotate, &inputs, &groups, Some((0, &rotate_msg)), EXTRA)?;
    let rotated = commit(net, &rotate, "burn first group and mint second group")?;

    let inputs = [(&rotated, 1)];
    let mut burn = build(&inputs, vec![output(UNIT, &bob)], vec![hex0x(b"change")], &deps)?;
    let single = [(0, &keys[1])];
    for (tag, valid) in [(b"MINT", false), (b"BURN", true)] {
        let msg = message(&[(&two, tag)])?;
        sign(&mut burn, &inputs, &single, Some((0, &msg)), EXTRA)?;
        if !valid {
            reject("burn action", burn.clone(), "Inputs[0].Type", ty)?;
        }
    }
    let burned = commit(net, &burn, "burn second group")?;

    let inputs = [(&rotated, 0), (&burned, 0)];
    let otx = &codes[segment as usize];
    let mut pay = build(
        &inputs,
        vec![output(2 * UNIT, &owner(otx, &keys[0])), output(UNIT, &owner(otx, &keys[1]))],
        vec![hex0x(b"left"), hex0x(b"right")],
        &payment_deps,
    )?;
    sign(&mut pay, &inputs, &groups, None, EXTRA)?;
    let mut changed = pay.clone();
    sign(&mut changed, &inputs, &groups, None, &changed_extra)?;
    changed["witnesses"][0] = pay["witnesses"][0].clone();
    reject("message-free extra witness", changed, "Inputs[0].Lock", lock)?;
    let paid = commit(net, &pay, "fund two OTX ranges with SighashAllOnly")?;

    let inputs = [(&paid, 0), (&paid, 1)];
    let mut ordered = vec![dep(deployed, 0), dep(base, 3), dep(deployed, segment)];
    if native {
        ordered.push(dep(deployed, 7));
    }
    let mut prefix = build(&inputs[..1], vec![output(2 * UNIT, &alice)], vec![hex0x(b"settled A")], &ordered)?;
    let first = sign_segment(&prefix, inputs[0], 0, &keys[0])?;
    prefix["witnesses"] = json!([hex0x(&wire::start()), first]);
    // Check the actual first authorization before asking the next signer.
    let check = net.dry_run(&prefix)?;
    let body = build(
        &inputs,
        vec![output(2 * UNIT, &alice), output(UNIT, &bob)],
        vec![hex0x(b"settled A"), hex0x(b"settled B")],
        &ordered,
    )?;
    let settle = extend_order(&prefix, body, inputs[1], &keys[1])?;
    ensure!(packed_tx(&prefix)?.calc_tx_hash() != packed_tx(&settle)?.calc_tx_hash());
    for (i, label, source) in [(0, "first OTX output", "Inputs[0].Lock"), (1, "second OTX output", "Inputs[1].Lock")] {
        let mut changed = settle.clone();
        changed["outputs_data"][i] = json!(hex0x(b"other"));
        reject(label, changed, source, otx)?;
    }
    let settled = commit(net, &settle, "settle two ordered ranges")?;
    Ok(
        json!({"mint":minted,"rotate":rotated,"burn":burned,"payment":paid,"prefix":{"tx":prefix,"result":check},"settlement":settled,
        "rejected":rejected,"resigned_message":changed_message,"resigned_extra":extra_cycles}),
    )
}
