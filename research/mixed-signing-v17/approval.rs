// SPDX-License-Identifier: MIT
//! One external Lock response, followed by one standard wallet session.
use super::*;

fn run_builder(net: &CkbDevnet, phase: &str) -> Result<()> {
    let program = std::env::var("MIXED_BUILDER")?;
    let mut child = Command::new(&program);
    child.env("APPROVAL_PHASE", phase).env("LOCAL_RPC", &net.rpc_url);
    if phase != "finish" {
        ensure!(child.status()?.success(), "failed {phase}");
        return Ok(());
    }
    let output = child.stderr(std::process::Stdio::inherit()).output()?;
    ensure!(output.status.success(), "failed {phase}");
    let text = String::from_utf8(output.stdout)?;
    let mut restore = Command::new(program);
    restore.env("APPROVAL_PHASE", "restore").env("LOCAL_RPC", &net.rpc_url);
    for mode in ["developer", "architect"] {
        let prefix = format!("checkpoint-{mode} ");
        let mut values = text.lines().filter_map(|s| s.strip_prefix(&prefix));
        let expected = values.next().context("missing checkpoint commitment")?;
        ensure!(expected.len() == 64 && expected.bytes().all(|c| c.is_ascii_hexdigit()) && values.next().is_none());
        restore.env(format!("EXPECTED_{mode}"), expected);
    }
    ensure!(restore.status()?.success(), "restore failed");
    Ok(())
}

pub(super) fn confirm(net: &CkbDevnet, receipt: &Value) -> Result<()> {
    let response = net.rpc("get_transaction", vec![receipt["tx_hash"].clone()])?;
    ensure!(response["tx_status"] == receipt["status"] && receipt["status"]["status"] == "committed");
    let view: ckb_jsonrpc_types::TransactionView = serde_json::from_value(response["transaction"].clone())?;
    let packed: packed::Transaction = view.inner.into();
    ensure!(view.hash.as_bytes() == packed.calc_tx_hash().as_slice());
    ensure!(packed.as_slice() == packed_tx(&receipt["tx"])?.as_slice());
    let root = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    for mode in ["developer", "architect"] {
        let data = fs::read(root.join(format!("{mode}-final.json")))?;
        let report: Value = serde_json::from_slice(&data)?;
        ensure!(report["packed"] == hex0x(packed.as_slice())[2..]);
    }
    eprintln!("Confirmed both final packed candidates including all witness bytes.");
    Ok(())
}

pub(super) fn approve(
    net: &CkbDevnet,
    plan: &Plan<'_>,
    issued: &Value,
    body: &Value,
    burn: &[u8],
    keys: &[SecretKey; 2],
) -> Result<Value> {
    let root = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let order = [(issued, 1), (issued, 2)];
    ensure!(plan.positions(&order, body)? == (1, 0));
    let genesis = net.get_block_by_number(0)?;
    let files = load_programs(Path::new("."), &PROGRAMS)?;
    let codes = files.iter().map(|f| ckb_hash_hex(f)).collect::<Vec<_>>();
    let review = |unsigned: &Value, phase: &str| -> Result<()> {
        let pending = packed_tx(unsigned)?;
        let data = json!({"genesis":genesis["header"]["hash"],"code_hashes":codes,
        "sha256":files.iter().map(|f|sha256_hex(f)).collect::<Vec<_>>(),
        "deployment":plan.deployment,"mixed":{"issued":issued,
            "redeemed":{"tx":unsigned,"tx_hash":hex0x(pending.calc_tx_hash().as_slice()),"status":{"status":"proposed"}}}});
        fs::write("target/pending.json", serde_json::to_vec_pretty(&data)?)?;
        run_builder(net, phase)?;
        let status = Command::new("node").arg("research/mixed-bundle/wallet.mjs").arg(phase).status()?;
        ensure!(status.success(), "wallet SDK comparison failed");
        Ok(())
    };
    let mut unsigned = body.clone();
    unsigned["witnesses"] = json!([hex0x(&args(burn, &[0; 65])), hex0x(&layout(None, &[0; 65])), hex0x(burn)]);
    review(&unsigned, "preview")?;
    sign(&mut unsigned, &order, &[(1, &keys[0])], None, burn)?;
    unsigned["witnesses"][0] = json!(hex0x(&args(burn, &[0; 65])));
    review(&unsigned, "request")?;
    let pending = packed_tx(&unsigned)?;
    let read = |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    let wallet = read("developer-request.json")?;
    let digest: [u8; 32] = serde_json::from_value(wallet["messages"][0]["digest"].clone())?;
    let mut message = pending.calc_tx_hash().as_slice().to_vec();
    for field in [&args(burn, &[0; 65])[..], burn] {
        message.extend_from_slice(&(field.len() as u64).to_le_bytes());
        message.extend_from_slice(field);
    }
    ensure!(digest == ckb_hash(&message), "independent standard digest");
    let (id, seal) = Secp256k1::new().sign_ecdsa_recoverable(&Message::from_digest(digest), &keys[1]).serialize_compact();
    let signature = [seal.as_slice(), &[i32::from(id) as u8]].concat();
    fs::write(root.join("approved.seal"), &signature)?;
    run_builder(net, "finish")?;
    let mut final_tx = unsigned.clone();
    final_tx["witnesses"][0] = json!(hex0x(&args(burn, &signature)));
    ensure!(final_tx == sign_pair(body.clone(), &order, 1, burn, keys)?);
    let expected = hex0x(packed_tx(&final_tx)?.as_slice());
    for mode in ["developer", "architect"] {
        let report = read(&format!("{mode}-final.json"))?;
        ensure!(report["packed"].as_str() == Some(&expected[2..]));
    }
    Ok(final_tx)
}
