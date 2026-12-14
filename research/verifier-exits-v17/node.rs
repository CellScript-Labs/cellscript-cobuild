// SPDX-License-Identifier: MIT
//! Only called with the disposable integration node from a fresh run.
use super::*;
use cellscript_ckb_adapter::{CellScriptAdapter, signing::Finalized};

pub(super) fn commit_sessions(
    net: &CkbDevnet,
    ctx: &Vm,
    full: &TransactionView,
    tx: &Value,
    step: &str,
    admissions: &[(&str, Finalized, Materialization)],
) -> Result<Value> {
    net.wait_tx_pool_tip(step)?;
    let adapter = CellScriptAdapter::connect(&net.rpc_url)?;
    let mut expected = BTreeSet::new();
    for mode in ["compiled-source", "independent"] {
        expected.insert((mode, "compact"));
        expected.insert((mode, "full"));
        if step == "rotate" {
            expected.insert((mode, "extended"));
        }
    }
    let mut selected = None;
    let mut rows = vec![];
    let mut costs = None;
    for (lane, signed, materialization) in admissions {
        let receipt = signed.receipt();
        let mode = receipt.artifact_assurance;
        ensure!(expected.remove(&(mode, *lane)), "unexpected or repeated {mode} {step} {lane}");
        ensure!(rpc(signed.transaction())? == *tx, "unexpected transaction for {mode} {step} {lane}");
        let accepted = adapter
            .dry_run_signing_session(signed, materialization)?
            .test_tx_pool_accept()
            .with_context(|| format!("pool {mode} {step} {lane}"))?;
        let pool = accepted.evidence();
        let dry = accepted.execution().evidence();
        ensure!(pool.tx_pool_accepted && !dry.tx_pool_acceptance);
        ensure!(pool.signed_serialized_transaction_hash == receipt.signed_serialized_transaction_hash);
        ensure!(pool.raw_transaction_hash == receipt.raw_transaction_hash && pool.bundle_hash == receipt.bundle_hash);
        ensure!(pool.aggregate_dry_run_cycles == dry.aggregate_cycles && pool.fee_shannons == 0);
        ensure!(pool.tx_pool_cycles > 0 && dry.aggregate_cycles > 0);
        let measured = (dry.aggregate_cycles, pool.tx_pool_cycles);
        ensure!(*costs.get_or_insert(measured) == measured, "different costs for identical signed bytes");
        rows.push(json!({"mode":mode, "lane":lane, "pool":pool}));
        if mode == "independent" && *lane == "full" {
            selected = Some((accepted, materialization));
        }
    }
    ensure!(expected.is_empty(), "missing admissions for {step}");
    let (accepted, materialization) = selected.context("missing independent full reservation")?;
    let cycles = accepted.evidence().aggregate_dry_run_cycles;
    let (mut tracker, journal) = restart::prepare(&adapter, ctx, step, full, materialization)?;
    // The existing driver also estimates the transaction, mines blocks,
    // inspects the committed witnesses and checks every input and output.
    let mut submitted = None;
    let record = crate::chain::commit_with(net, tx, step, || {
        let ack = accepted.submit_with_recovery(&mut tracker, |snapshot| journal.persist(snapshot))?;
        let hash = json!(ack.submitted_transaction_hash);
        submitted = Some(ack);
        Ok(hash)
    })?;
    let ack = submitted.context("missing submission")?;
    let confirmation = adapter.wait_for_protocol_bundle_confirmation(&ack, materialization, 1, 10, 30)?;
    tracker.confirmed(&confirmation)?;
    drop(tracker);
    let restored = journal.follow(net, &adapter, &confirmation)?;
    ensure!(record["tx_hash"] == ack.submitted_transaction_hash && record["cycles"] == format!("0x{cycles:x}"));
    ensure!(record["status"]["block_hash"] == confirmation.block_hash);
    ensure!(record["status"]["block_number"] == format!("0x{:x}", confirmation.block_number));
    ensure!(record["status"]["tx_index"] == format!("0x{:x}", confirmation.transaction_index));
    preflight::append(
        "node.json",
        json!({"step":step, "lanes":rows, "submission":ack, "confirmation":confirmation, "restored":restored}),
    )?;
    Ok(record)
}
