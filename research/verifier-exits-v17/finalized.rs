// SPDX-License-Identifier: MIT
//! Retain private records only until the independent packed comparison.
use super::*;
use cellscript_ckb_adapter::signing::Finalized;

impl Review<'_> {
    // Use the same signatures as the serial path. Policy writers can answer
    // together. The standard wallet covers their actual packed values.
    fn parallel(&self, cells: &[ProtocolBundleLiveCellObservation], responses: &[Response]) -> Result<(Finalized, Value)> {
        let start = || Session::with_inputs(self, self.prep, self.unsigned, cells, self.writers()?);
        let mut live = start()?;
        let (wallet, policy) = responses.split_last().context("wallet response")?;
        let n = policy.len();
        ensure!(n > 0 && wallet.request.writer == n);
        let mut batch = policy.to_vec();
        batch.sort_by_key(|r| std::cmp::Reverse(r.request.writer));
        ensure!(live.ready()?.iter().eq(batch.iter().rev().map(|r| &r.request)));

        let initial = live.checkpoint()?;
        let mut refused = Vec::new();
        let mut reject = |control: &str, replies: Vec<Response>| -> Result<()> {
            ensure!(live.submit_parallel(replies).is_err(), "accepted {control}");
            let restored = live.checkpoint()?;
            ensure!(restored == initial && live.responses().is_empty());
            ensure!(live.candidate().data().as_slice() == self.unsigned.data().as_slice());
            let state = live.schedule()?;
            refused.push(json!({
                "control":control, "checkpoint":restored.commitment, "progress":state.progress, "placements":state.placements
            }));
            Ok(())
        };
        let mut early = batch.clone();
        early[n - 1] = wallet.clone();
        reject("wallet-before-policy", early)?;
        let mut stale = batch.clone();
        stale[n - 1].request.descriptor.push('0');
        reject("stale-request", stale)?;
        if n > 1 {
            let mut duplicate = batch.clone();
            duplicate[n - 1] = batch[0].clone();
            reject("duplicate-owner", duplicate)?;
        }
        // Change a signature byte in the final response while preserving
        // the complete frame and all prior valid signatures.
        let mut invalid = batch.clone();
        *invalid[n - 1].seal.last_mut().context("empty policy proof")? ^= 1;
        reject("invalid-final-proof", invalid)?;

        live.submit_parallel(batch.clone())?;
        // Delay each writer with at least one later response. Resume using
        // only the new checkpoint and review the first unresolved member.
        let mut delayed = Vec::new();
        for writer in 0..n - 1 {
            let mut replies = batch.clone();
            let missing = replies.remove(n - 1 - writer);
            ensure!(missing.request.writer == writer);
            let mut waiting = start()?;
            waiting.submit_parallel(replies)?;
            let saved = waiting.checkpoint()?;
            let mut restored = start()?.resume(&saved.bytes, &saved.commitment)?;
            ensure!(restored.ready()?.as_slice() == std::slice::from_ref(&missing.request));
            let state = restored.schedule()?;
            ensure!(state == waiting.schedule()?);
            let observed = self.review_delayed(&restored, &missing.request)?;
            ensure!(restored.checkpoint()? == saved && restored.schedule()? == state);
            let (progress, placements) = (state.progress, state.placements);
            restored.submit(missing)?;
            ensure!(restored.ready()?.as_slice() == std::slice::from_ref(&wallet.request));
            ensure!(restored.candidate().data().as_slice() == live.candidate().data().as_slice());
            delayed.push(json!({
                "writer":writer, "observed":observed, "progress":progress, "placements":placements,
                "checkpoint":String::from_utf8(saved.bytes)?, "commitment":saved.commitment
            }));
        }
        let checkpoint = live.checkpoint()?;
        let mut resumed = start()?.resume(&checkpoint.bytes, &checkpoint.commitment)?;
        ensure!(resumed.responses() == live.responses());
        let pending = resumed.ready()?;
        ensure!(pending.as_slice() == std::slice::from_ref(&wallet.request));
        let state = resumed.schedule()?;
        ensure!(state == live.schedule()?);
        let (partial, partial_placements) = (state.progress, state.placements);
        resumed.submit_parallel(vec![wallet.clone()])?;
        let complete = resumed.schedule()?;
        let evidence = json!({
            "initial": String::from_utf8(initial.bytes)?,
            "refused": refused,
            "delayed": delayed,
            "checkpoint": String::from_utf8(checkpoint.bytes)?,
            "commitment": checkpoint.commitment,
            "partial": partial,
            "partial_placements": partial_placements,
            "wallet_request": wallet.request.commitment()?,
            "complete": complete.progress,
            "complete_placements": complete.placements,
        });
        Ok((resumed.finish()?, evidence))
    }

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
        let mut placements = Vec::new();
        for response in session.responses() {
            replay.submit(response.clone())?;
            let current = replay.schedule()?;
            progress.push(current.progress);
            placements.push(current.placements);
        }
        ensure!(replay.schedule()? == session.schedule()?);
        let (parallel, comparison) = self.parallel(&cells, session.responses())?;
        let requests =
            session.responses().iter().map(|r| serde_json::to_string(&r.request)).collect::<serde_json::Result<Vec<_>>>()?;
        let signed = session.finish()?;
        let receipt = signed.receipt();
        ensure!(parallel.receipt() == receipt);
        ensure!(parallel.transaction().data().as_slice() == signed.transaction().data().as_slice());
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
                "schedule":schedule, "progress":progress, "placements":placements, "parallel":comparison,
                "requests":requests, "checkpoint":String::from_utf8(checkpoint.bytes)?,
                "checkpoint_commitment":checkpoint.commitment,
                "receipt":serde_json::to_string(receipt)?, "commitment":receipt.commitment()?,
            }),
        )?;
        // Carry the restored batch through the ordinary node admission path.
        Ok(parallel)
    }
}
