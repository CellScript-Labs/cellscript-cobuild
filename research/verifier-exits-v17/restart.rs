// SPDX-License-Identifier: MIT
//! Private, write-once files in the fresh trial's disposable directory.
//! Rebuild only an observer. The normal submission path is the sole sender.
use super::*;
use cellscript_ckb_adapter::{
    CellScriptAdapter, ProtocolBundleConfirmationEvidence,
    recovery::{
        ProtocolBundleRecovery, RecoveryCandidate, RecoveryIntent, RecoveryJournalIdentity, RecoveryPolicy, RecoveryState,
        RecoverySubject, RecoverySubmissionSnapshot,
    },
};
use ckb_types::H256;
use std::io::Write;

pub(super) struct Journal {
    dir: PathBuf,
    intent: RecoveryIntent,
    policy: RecoveryPolicy,
}

pub(super) fn prepare(
    adapter: &CellScriptAdapter,
    ctx: &Vm,
    step: &str,
    unsigned: &TransactionView,
    materialization: &Materialization,
) -> Result<(ProtocolBundleRecovery, Journal)> {
    let live = adapter.verify_protocol_bundle_live_inputs(unsigned, materialization)?;
    let dependencies = adapter.verify_protocol_bundle_live_dependencies(unsigned, materialization, &live)?;
    let inputs = unsigned
        .inputs()
        .into_iter()
        .map(|input| ctx.get_cell(&input.previous_output()).context("missing CPC input"))
        .collect::<Result<Vec<_>>>()?;
    let [(input, _)] = inputs.as_slice() else { bail!("single-cell policy expected") };
    let mut subjects = vec![RecoverySubject::Lock(input.lock())];
    if let Some(policy) = input.type_().to_opt() {
        ensure!(step != "initialize");
        subjects.push(RecoverySubject::Type(policy));
    } else {
        ensure!(step == "initialize");
    }
    let mut intent_bytes = b"cellscript-cpc-trial-operation-v1\0".to_vec();
    intent_bytes.extend_from_slice(step.as_bytes());
    intent_bytes.push(0);
    intent_bytes.extend_from_slice(unsigned.hash().as_slice());
    let intent = RecoveryIntent::new(
        CHAIN.into(),
        H256::from_slice(&decode_hex(GENESIS)?)?,
        H256::from(ckb_hash(&intent_bytes)),
        subjects,
        0,
        UNIT,
    )?;
    let policy = RecoveryPolicy { maximum_rebuilds: 0, maximum_observations: 4, required_confirmations: 1 };
    let mut tracker = ProtocolBundleRecovery::new(intent.clone(), policy)?;
    tracker.bind_candidate(
        &intent,
        RecoveryCandidate {
            transaction: unsigned,
            materialization,
            resolved_inputs: &inputs,
            live_resolution: &live,
            dependency_resolution: &dependencies,
        },
    )?;
    let dir = PathBuf::from(std::env::var("RUN_DIR")?).join(format!("private-journal-{step}"));
    fs::create_dir(&dir)?;
    fs::File::open(dir.parent().context("journal parent")?)?.sync_all()?;
    Ok((tracker, Journal { dir, intent, policy }))
}

impl Journal {
    fn write(&self, file: &str, bytes: &[u8]) -> Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(self.dir.join(file))?;
        out.write_all(bytes)?;
        out.sync_all()?;
        Ok(())
    }

    pub(super) fn persist(&self, snapshot: &RecoverySubmissionSnapshot) -> Result<String> {
        ensure!(snapshot.identity().signing_receipt_commitment().is_some());
        self.write("unsigned", snapshot.unsigned_transaction().data().as_slice())?;
        self.write("signed", snapshot.signed_transaction().data().as_slice())?;
        self.write("identity", &serde_json::to_vec(snapshot.identity())?)?;
        fs::File::open(&self.dir)?.sync_all()?;
        self.write("commitment", snapshot.commitment()?.as_bytes())?;
        fs::File::open(&self.dir)?.sync_all()?;
        Ok(fs::read_to_string(self.dir.join("commitment"))?)
    }

    pub(super) fn follow(
        &self,
        net: &CkbDevnet,
        adapter: &CellScriptAdapter,
        expected: &ProtocolBundleConfirmationEvidence,
    ) -> Result<Value> {
        let tx = |file: &str| -> Result<TransactionView> {
            Ok(packed::Transaction::from_slice(&fs::read(self.dir.join(file))?)?.into_view())
        };
        let identity_text = fs::read_to_string(self.dir.join("identity"))?;
        let identity: RecoveryJournalIdentity = serde_json::from_str(&identity_text)?;
        let anchor = fs::read_to_string(self.dir.join("commitment"))?;
        let unsigned = tx("unsigned")?;
        let signed = tx("signed")?;
        let mut observer = identity.restore_observation_only(&anchor, &self.intent, self.policy, 0, &unsigned, &signed)?;
        ensure!(observer.state() == RecoveryState::SubmissionUnknown);
        let hash = observer.original_transaction_hash().clone();
        let genesis = self.intent.genesis_hash();

        // Same CKB ID, original placeholders instead of the signed witnesses.
        let mut changed = adapter.get_transaction_status(&hash)?.context("missing committed transaction")?;
        changed.transaction =
            Some(ckb_jsonrpc_types::ResponseFormat::json(ckb_jsonrpc_types::TransactionView::from(unsigned.clone())));
        let error = observer
            .observe_transaction(CHAIN, genesis, &hash, Some(changed))
            .err()
            .context("observer admitted the unsigned witness placeholders")?;
        ensure!(error.to_string() == "committed ProtocolBundle transaction differs from the signed bytes");
        ensure!(observer.state() == RecoveryState::SubmissionUnknown && observer.observations() == 0);

        observer.observe_transaction(CHAIN, genesis, &hash, adapter.get_transaction_status(&hash)?)?;
        ensure!(observer.state() == RecoveryState::Included);
        let tip: ckb_jsonrpc_types::HeaderView = serde_json::from_value(net.rpc("get_tip_header", vec![])?)?;
        let confirmed = observer.observe_confirmation(
            CHAIN,
            genesis,
            &hash,
            adapter.get_transaction_status(&hash)?,
            tip.hash,
            tip.inner.number.value(),
        )?;
        ensure!(observer.state() == RecoveryState::Confirmed && confirmed.required_depth_observed);
        let location = confirmed.inclusion;
        ensure!(hex0x(location.block_hash.as_bytes()) == expected.block_hash);
        ensure!(location.block_number == expected.block_number && location.transaction_index == expected.transaction_index);
        ensure!(confirmed.signed_serialized_transaction_hash == expected.signed_serialized_transaction_hash);
        ensure!(confirmed.confirmation_count == expected.confirmation_count);
        ensure!(hex0x(confirmed.observed_tip_hash.as_bytes()) == expected.observed_tip_hash);
        ensure!(observer.observations() == 2 && observer.reorgs_observed() == 0);
        Ok(json!({
            "identity":identity_text, "commitment":anchor, "substituted_body_rejected":true,
            "observations":observer.observations(),"reorgs":observer.reorgs_observed(),
            "block_hash":hex0x(location.block_hash.as_bytes()), "block_number":location.block_number,
            "transaction_index":location.transaction_index,"depth":confirmed.confirmation_count,
            "tip_hash":hex0x(confirmed.observed_tip_hash.as_bytes()), "tip_number":confirmed.observed_tip_number,
        }))
    }
}
