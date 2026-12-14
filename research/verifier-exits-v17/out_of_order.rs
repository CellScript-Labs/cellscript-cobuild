// SPDX-License-Identifier: MIT
// Included in cpc::preflight. Use the selector and execution observer from
// ordinary dispatch without appending a synthetic signing request to its log.
impl Review<'_> {
    pub(super) fn review_delayed(&self, session: &Session<'_, Review<'_>>, request: &Request) -> Result<Value> {
        let stage = ReviewStage::Approval {
            request,
            rejection: cellscript_ckb_adapter::signing::ProofRejection {
                verifier: NonZeroI8::new(1).unwrap(),
                policy: NonZeroI8::new(48).unwrap(),
            },
        };
        let mut observed = Value::Null;
        self.with_transition(|t| {
            let call = t.review_execution(
                session,
                stage,
                decode,
                |tx| self.select(tx),
                |probe, script, trace| {
                    observed = groups::watch::checked(self.ctx, probe, script, 48, trace)?;
                    execution(script, &observed)
                },
            )?;
            ensure!(request.descriptor == call.descriptor && request.message.digest()? == call.digest);
            Ok(())
        })?;
        Ok(observed)
    }
}
