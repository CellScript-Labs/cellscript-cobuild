// SPDX-License-Identifier: MIT
//! Observe the next actual verifier call on a disposable copy before requesting a seal.
use super::*;

fn compare(observed: &Value, expected: &[Member], digest: Hash) -> Result<()> {
    let children = observed["children"].as_array().context("children")?;
    ensure!(children.len() == expected.len() && observed["call"]["digest"] == hex0x(&digest));
    for (member, child) in expected.iter().zip(children) {
        ensure!(observed["verifier"] == hex0x(&member.verifier));
        ensure!(child["algorithm"] == member.algorithm && child["digest"] == hex0x(&digest));
        ensure!(child["key"] == hex0x(&member.key[..20]) && member.key[20..] == [0; 12]);
    }
    Ok(())
}

impl Review<'_> {
    pub(super) fn before_dispatch(&self, session: &Session<'_, Review<'_>>, request: &Request, lane: &str) -> Result<()> {
        let plan = self.plan()?;
        let count = plan.approvals.len();
        let i = request.writer;
        ensure!(session.ready()?.iter().any(|r| r == request));
        ensure!(i <= count && session.responses().iter().map(|r| r.request.writer).eq(0..i));
        ensure!(session.unsigned().data().as_slice() == self.unsigned.data().as_slice());
        let hash = digest(self.unsigned, &self.script);
        let mut extra = Vec::new();
        for (j, member) in plan.approvals.iter().enumerate() {
            if let Some(response) = session.responses().get(j) {
                check(member, hash, &response.seal)?;
                extra.extend_from_slice(&response.seal);
            } else {
                let n = match member.encoding {
                    SealEncoding::Fixed { bytes } => bytes,
                    SealEncoding::U32Le { maximum, .. } => maximum,
                };
                extra.extend_from_slice(&member.encoding.encode(&vec![0; n as usize])?);
            }
        }
        let probe = replace(self.unsigned, 1, extra)?;
        ensure!(probe.data().raw().as_slice() == self.unsigned.data().raw().as_slice());
        let policy = i < count;
        if policy {
            request.check_packed_site(self.sites.sites()[0].packed().context("CPC site")?, &probe)?;
            ensure!(request.message.digest()? == hash);
        } else {
            ensure!(session.candidate().data().as_slice() == probe.data().as_slice());
            ensure!(request.message.digest()? == message(&probe, 0)?);
        }
        // This is a private diagnostic copy. Never submit a probe or treat
        // a failing signature as approval by the member.
        let observed = groups::watch::inspect(self.ctx, &probe, &self.script, if policy { 48 } else { 0 }, &[])?;
        let expected = &plan.approvals[..count.min(i + 1)];
        compare(&observed, expected, hash)?;
        if policy {
            let approval = &observed["children"][i];
            let proof = lock(&probe, 1)?;
            let bytes = plan.proofs(&proof)?[i];
            ensure!(bytes.iter().all(|b| *b == 0) && approval["proof_hash"] == ckb_hash_hex(bytes));
        }
        let mut bad = expected.to_vec();
        bad.last_mut().unwrap().key[0] ^= 1;
        ensure!(compare(&observed, &bad, hash).is_err());
        let mut bad = expected.to_vec();
        bad.last_mut().unwrap().algorithm ^= 1;
        ensure!(compare(&observed, &bad, hash).is_err());
        let mut bad = expected.to_vec();
        bad.last_mut().unwrap().verifier[0] ^= 1;
        ensure!(compare(&observed, &bad, hash).is_err());
        let mut stale = hash;
        stale[0] ^= 1;
        ensure!(compare(&observed, expected, stale).is_err());
        ensure!(compare(&observed, &expected[1..], hash).is_err());
        let out = PathBuf::from(std::env::var("RUN_DIR")?).join("preflight.json");
        let mut events: Vec<Value> = if out.exists() { serde_json::from_slice(&fs::read(&out)?)? } else { vec![] };
        events.push(json!({
            "step":STEPS[self.step],"mode":self.prep.artifact_assurance,"lane":lane,"writer":i,
            "wallet":!policy,"request_digest":hex0x(&request.message.digest()?),
            "candidate":ckb_hash_hex(session.candidate().data().as_slice()),
            "probe":observed["transaction"],"digest":observed["call"]["digest"],"verifier":observed["verifier"],
            "last":observed["children"][expected.len()-1],"calls":expected.len(),"exit":observed["exit"],
            "cycles":observed["type_cycles"]
        }));
        fs::write(out, serde_json::to_string_pretty(&events)? + "\n")?;
        Ok(())
    }
}
