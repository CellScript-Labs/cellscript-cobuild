// SPDX-License-Identifier: MIT
//! Feed the measured invocation stream to the SDK. No signing authority is
//! derived from the expected rejection of an all-zero approval.
use super::*;
use cellscript_artifact_checker::transcript::{PackedTranscript, Span};
use cellscript_ckb_adapter::signing::cpc::{ReviewStage, TypeExecution, VerifierCall};
use std::num::NonZeroI8;

fn bytes(field: &Value) -> Result<Vec<u8>> {
    decode_hex(field.as_str().context("missing bytes")?)
}

fn hash(field: &Value) -> Result<Hash> {
    bytes(field)?.try_into().ok().context("invalid digest width")
}

fn quantity(field: &Value) -> Result<u32> {
    Ok(field.as_u64().context("missing unsigned integer")?.try_into()?)
}

fn execution(script: &packed::Script, observed: &Value) -> Result<TypeExecution> {
    let call = &observed["call"];
    let mut calls = Vec::new();
    for child in observed["children"].as_array().context("missing verifier observations")? {
        let mut key = [0; 32];
        let payload = bytes(&child["key"])?;
        ensure!(payload.len() == 20);
        key[..20].copy_from_slice(&payload);
        calls.push(VerifierCall {
            algorithm: quantity(&child["algorithm"])?,
            verifier: hash(&observed["verifier"])?,
            digest: hash(&child["digest"])?,
            key,
            proof_bytes: quantity(&child["proof_bytes"])?,
            proof_hash: hash(&child["proof_hash"])?,
        });
    }
    // inspect() already matched both ELF files against the measured
    // VM program hashes and the selected Type's data2 code hash.
    Ok(TypeExecution {
        packed_hash: hash(&observed["transaction"])?,
        script_hash: script.calc_script_hash().unpack(),
        executable: script.code_hash().unpack(),
        transcript: PackedTranscript {
            personalization: bytes(&call["domain"])?,
            prefix: bytes(&call["prefix"])?,
            suffix: bytes(&call["suffix"])?,
            spans: vec![Span { offset: quantity(&call["start"])?, length: quantity(&call["size"])? }],
        },
        digest: hash(&call["digest"])?,
        calls,
        exit: observed["exit"].as_i64().context("Type exit")?.try_into()?,
    })
}

fn append(name: &str, row: Value) -> Result<()> {
    let out = PathBuf::from(std::env::var("RUN_DIR")?).join(name);
    let mut rows: Vec<Value> = if out.exists() { serde_json::from_slice(&fs::read(&out)?)? } else { vec![] };
    rows.push(row);
    fs::write(out, serde_json::to_string_pretty(&rows)? + "\n")?;
    Ok(())
}

impl Review<'_> {
    pub(super) fn before_dispatch(
        &self,
        session: &Session<'_, Review<'_>>,
        request: &Request,
        lane: &str,
    ) -> Result<()> {
        let i = request.writer;
        let policy = i < self.placeholders.len();
        let mut stale = request.clone();
        stale.session.push('0');
        let stage = |req| {
            if policy {
                ReviewStage::Approval { request: req, rejection: NonZeroI8::new(48).unwrap() }
            } else {
                ReviewStage::SecpWallet(req)
            }
        };
        let mut observed = Value::Null;
        self.with_transition(|t| {
            ensure!(t.review_execution(session, stage(&stale), decode, |_, _| unreachable!()).is_err());
            ensure!(t.review_execution(session, ReviewStage::Signed, decode, |_, _| unreachable!()).is_err());
            t.review_execution(session, stage(request), decode, |probe, script| {
                observed = groups::watch::inspect(self.ctx, probe, script, if policy { 48 } else { 0 }, &[])?;
                execution(script, &observed)
            })?;
            let mut bad = execution(t.policy_type, &observed)?;
            bad.calls.last_mut().context("missing invocation")?.proof_hash[0] ^= 1;
            ensure!(t.review_execution(session, stage(request), decode, |_, _| Ok(bad)).is_err());
            Ok(())
        })?;
        let n = observed["children"].as_array().context("calls")?.len();
        append(
            "preflight.json",
            json!({
                "step":STEPS[self.step],"mode":self.prep.artifact_assurance,"lane":lane,"writer":i,
                "wallet":!policy,"request_digest":hex0x(&request.message.digest()?),
                "candidate":ckb_hash_hex(session.candidate().data().as_slice()),
                "probe":observed["transaction"],"digest":observed["call"]["digest"],"verifier":observed["verifier"],
                "last":observed["children"][n-1],"calls":n,"exit":observed["exit"],"cycles":observed["type_cycles"]
            }),
        )
    }

    pub(super) fn signed(&self, session: &Session<'_, Review<'_>>, lane: &str) -> Result<()> {
        let mut observed = Value::Null;
        self.with_transition(|t| {
            t.review_execution(session, ReviewStage::Signed, decode, |tx, script| {
                ensure!(tx.data().as_slice() == session.candidate().data().as_slice());
                observed = groups::watch::inspect(self.ctx, tx, script, 0, &[])?;
                execution(script, &observed)
            })?;
            let mut stale = execution(t.policy_type, &observed)?;
            stale.packed_hash = ckb_hash(session.unsigned().data().as_slice());
            ensure!(t.review_execution(session, ReviewStage::Signed, decode, |_, _| Ok(stale)).is_err());
            Ok(())
        })?;
        append(
            "signed.json",
            json!({
                "step":STEPS[self.step],"mode":self.prep.artifact_assurance,"lane":lane,"execution":observed
            }),
        )
    }
}
