// SPDX-License-Identifier: MIT
//! Joint rotation permits a change to the final unsigned witness reservation.
//! There is no permission to add inputs, change outputs or switch groups.
use super::*;

impl Review<'_> {
    pub(super) fn check_extension(&self, parent: &Value, ty: &Value, source: &Source, expected: &TransactionView) -> Result<()> {
        ensure!(self.step == 3 && self.placeholders == [65, 96, 65, 96]);
        let widths = [65u32, 96, 65, 1];
        let partial = replace(self.unsigned, 1, vec![0; widths.iter().sum::<u32>() as usize])?;
        let preparations = self.build.prepare(self.ctx, parent, &partial, ty, false)?;
        let (prep, materialization) = preparations
            .iter()
            .find(|(p, _)| p.artifact_assurance == self.prep.artifact_assurance)
            .context("missing partial preparation")?;
        let old = Review { prep, materialization, unsigned: &partial, placeholders: &widths, script: self.script.clone(), ..*self };
        let start = || Session::new(&old, prep, &partial, old.writers()?);
        let next = || Session::new(self, self.prep, self.unsigned, self.writers()?);
        let mut pending = start()?;
        for request in pending.ready()? {
            pending.submit(old.respond(request, source)?)?;
        }
        ensure!(pending.ready()?.iter().map(|r| r.writer).eq([4]));
        let encoded = serde_json::to_vec(pending.responses())?;
        let restored = start()?.resume(serde_json::from_slice::<Vec<Response>>(&encoded)?)?;
        ensure!(next()?.resume(restored.responses().to_vec()).is_err());
        let denied = next()?.extend_from(&restored, |_, _, _| Ok(false))?;
        ensure!(denied.responses().is_empty());
        let mut extended = next()?.extend_from(&restored, |from, to, approval| {
            ensure!(from.preparation().artifact_assurance == to.preparation().artifact_assurance);
            ensure!(from.unsigned().data().raw().as_slice() == to.unsigned().data().raw().as_slice());
            // Reconstruct the only permitted edit in full, including framing.
            let resized = replace(from.unsigned(), 1, vec![0; 322])?;
            ensure!(resized.data().as_slice() == to.unsigned().data().as_slice());
            Ok(approval.request.writer < 3)
        })?;
        ensure!(extended.responses().iter().map(|r| r.request.writer).eq(0..3));
        for (prior, current) in restored.responses().iter().zip(extended.responses()) {
            ensure!(prior.seal == current.seal && prior.request.digest == current.request.digest);
            ensure!(prior.request != current.request);
        }
        // The fourth writer has a different reservation even though its CPC
        // digest is unchanged. Reissue that request before asking the wallet.
        let last = restored.responses()[3].clone();
        ensure!(extended.submit(last.clone()).is_err());
        for index in [3, 4] {
            let mut ready = extended.ready()?;
            ensure!(ready.len() == 1 && ready[0].writer == index);
            if index == 3 {
                ensure!(ready[0].digest == last.request.digest && ready[0] != last.request);
            }
            extended.submit(self.respond(ready.remove(0), source)?)?;
        }
        ensure!(expected.data().as_slice() == extended.finish()?.data().as_slice());
        Ok(())
    }
}
