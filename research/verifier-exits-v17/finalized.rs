// SPDX-License-Identifier: MIT
//! Retain private records only until the independent packed comparison.
use super::*;
use cellscript_ckb_adapter::signing::Finalized;

impl Review<'_> {
    pub(super) fn finalize(&self, session: Session<'_, Review<'_>>, lane: &str) -> Result<Finalized> {
        let checkpoint = session.checkpoint()?;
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
                "requests":requests, "checkpoint":String::from_utf8(checkpoint.bytes)?,
                "checkpoint_commitment":checkpoint.commitment,
                "receipt":serde_json::to_string(receipt)?, "commitment":receipt.commitment()?,
            }),
        )?;
        Ok(signed)
    }
}
