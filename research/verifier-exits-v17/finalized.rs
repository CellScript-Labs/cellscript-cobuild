// SPDX-License-Identifier: MIT
//! Retain private records only until the independent packed comparison.
use super::*;
use cellscript_ckb_adapter::signing::Finalized;

impl Review<'_> {
    pub(super) fn finalize(&self, session: Session<'_, Review<'_>>, lane: &str) -> Result<Finalized> {
        let checkpoint = session.checkpoint()?;
        // Replay in actual checkpoint order, including retained approvals on
        // the extended transaction. Derive the plan again from policy.
        let out_point = self.unsigned.inputs().get(0).context("policy input")?.previous_output();
        let (output, data) = self.ctx.get_cell(&out_point).context("policy predecessor")?;
        let cells = [ProtocolBundleLiveCellObservation { out_point, output, data }];
        let mut replay = Session::with_inputs(self, self.prep, self.unsigned, &cells, self.writers()?)?;
        let schedule = serde_json::to_value(replay.schedule()?)?;
        let mut progress = Vec::new();
        for response in session.responses() {
            replay.submit(response.clone())?;
            progress.push(replay.progress()?);
        }
        ensure!(replay.schedule()? == session.schedule()?);
        let requests =
            session.responses().iter().map(|r| serde_json::to_string(&r.request)).collect::<serde_json::Result<Vec<_>>>()?;
        let signed = session.finish()?;
        let receipt = signed.receipt();
        ensure!(receipt.artifact_assurance == self.prep.artifact_assurance);
        ensure!(receipt.bundle_hash == self.prep.bundle_hash);
        ensure!(receipt.unsigned_serialized_transaction_hash == ckb_hash_hex(self.unsigned.data().as_slice()));
        ensure!(receipt.signed_serialized_transaction_hash == ckb_hash_hex(signed.transaction().data().as_slice()));
        preflight::append(
            "private-finalized.json",
            json!({
                "step":STEPS[self.step], "lane":lane, "mode":self.prep.artifact_assurance,
                "packed":hex::encode(signed.transaction().data().as_slice()),
                "unsigned":hex::encode(self.unsigned.data().as_slice()),
                "schedule":schedule, "progress":progress,
                "requests":requests, "checkpoint":String::from_utf8(checkpoint.bytes)?,
                "checkpoint_commitment":checkpoint.commitment,
                "receipt":serde_json::to_string(receipt)?, "commitment":receipt.commitment()?,
            }),
        )?;
        Ok(signed)
    }
}
