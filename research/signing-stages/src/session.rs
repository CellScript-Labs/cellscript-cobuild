// SPDX-License-Identifier: MIT
use super::*;
#[cfg(not(feature = "cpc"))]
use cellscript_artifact_checker::transcript::{PackedTranscript, Span};
#[cfg(not(feature = "cpc"))]
use cellscript_ckb_adapter::signing::{Authority, Response, Seal, Session, Writer};
use secp256k1::ecdsa::{RecoverableSignature, RecoveryId};

const DOMAIN: &[u8] = b"cs-approval-v1";
fn args(tx: &TransactionView, i: usize) -> Result<packed::WitnessArgs> {
    Ok(packed::WitnessArgs::from_slice(&tx.witnesses().get(i).context("slot")?.raw_data())?)
}
pub(super) fn lock(tx: &TransactionView, i: usize) -> Result<Bytes> {
    Ok(args(tx, i)?.lock().to_opt().context("seal")?.raw_data())
}
pub(super) fn replace(tx: &TransactionView, i: usize, seal: Vec<u8>) -> Result<TransactionView> {
    let mut witnesses: Vec<_> = tx.witnesses().into_iter().collect();
    let arg = args(tx, i)?.as_builder().lock(Some(Bytes::from(seal)).pack()).build();
    witnesses[i] = arg.as_bytes().pack();
    Ok(tx.as_advanced_builder().set_witnesses(witnesses).build())
}

// Independent message construction for this fixture's singleton input groups.
pub(super) fn message(tx: &TransactionView, i: usize) -> Result<[u8; 32]> {
    if i == 2 {
        let mut digest = [0; 32];
        let mut hash = blake2b_ref::Blake2bBuilder::new(32).personal(DOMAIN).build();
        hash.update(tx.data().raw().as_slice());
        hash.finalize(&mut digest);
        return Ok(digest);
    }
    let first = args(tx, i)?.as_builder().lock(Some(Bytes::from(vec![0; 65])).pack()).build();
    let mut preimage = tx.hash().as_slice().to_vec();
    let mut append = |w: &[u8]| {
        preimage.extend_from_slice(&(w.len() as u64).to_le_bytes());
        preimage.extend_from_slice(w);
    };
    append(first.as_slice());
    for extra in tx.witnesses().into_iter().skip(tx.inputs().len()) {
        append(&extra.raw_data());
    }
    Ok(ckb_hash(&preimage))
}

pub(super) fn sign(digest: [u8; 32], key: &SecretKey) -> Vec<u8> {
    let (id, sig) = Secp256k1::new().sign_ecdsa_recoverable(&Message::from_digest(digest), key).serialize_compact();
    [sig.as_slice(), &[i32::from(id) as u8]].concat()
}
pub(super) fn recovered(digest: [u8; 32], seal: &[u8]) -> Result<[u8; 32]> {
    ensure!(seal.len() == 65);
    let sig = RecoverableSignature::from_compact(&seal[..64], RecoveryId::try_from(i32::from(seal[64]))?)?;
    let secp = Secp256k1::new();
    let msg = Message::from_digest(digest);
    let pk = secp.recover_ecdsa(&msg, &sig)?;
    secp.verify_ecdsa(&msg, &sig.to_standard(), &pk)?;
    Ok(ckb_hash(&pk.serialize()))
}

#[cfg(not(feature = "cpc"))]
struct Review<'a> {
    tx: &'a TransactionView,
    ctx: &'a Vm,
    participants: &'a [[u8; 32]],
    interface: [u8; 32],
    prep: &'a Preparation,
    ty: &'a packed::Script,
}
#[cfg(not(feature = "cpc"))]
impl Review<'_> {
    fn writers(&self) -> Result<Vec<Writer>> {
        let tx = self.tx;
        let mut writers = vec![];
        let mint = tx.inputs().len() == 2;
        ensure!(self.participants.len() == if mint { 3 } else { 1 });
        ensure!(tx.witnesses().len() == self.participants.len());
        for (i, &owner) in self.participants.iter().enumerate() {
            let (policy, verifier, transcript) = if i == 2 {
                ensure!(self.ty.args().raw_data()[..20] == owner[..20]);
                ensure!(tx.outputs().get(0).unwrap().type_().to_opt().as_ref() == Some(self.ty));
                (
                    self.ty.clone(),
                    AUTH,
                    PackedTranscript {
                        personalization: DOMAIN.to_vec(),
                        prefix: vec![],
                        suffix: vec![],
                        spans: vec![Span { offset: 12, length: tx.data().raw().as_slice().len().try_into()? }],
                    },
                )
            } else {
                let (prev, _) = self.ctx.get_cell(&tx.inputs().get(i).context("input")?.previous_output()).context("live")?;
                ensure!(prev.lock() == script(&wallet(&owner))?);
                let first = tx.witnesses().get(i).unwrap().raw_data();
                let mut prefix = [tx.hash().as_slice(), &(first.len() as u64).to_le_bytes(), &first].concat();
                let mut spans = vec![];
                if mint {
                    let extra = tx.witnesses().get(2).unwrap().raw_data();
                    ensure!(extra.len() == 85 && tx.data().as_slice().ends_with(&extra));
                    prefix.extend_from_slice(&85u64.to_le_bytes());
                    spans.push(Span { offset: (tx.data().as_slice().len() - 85).try_into()?, length: 85 });
                }
                (prev.lock(), SECP, PackedTranscript { personalization: b"ckb-default-hash".to_vec(), prefix, spans, suffix: vec![] })
            };
            writers.push(Writer {
                owner,
                policy: policy.calc_script_hash().as_slice().try_into()?,
                verifier: decode_hex(verifier)?.try_into().expect("verifier hash"),
                replay_context: decode_hex(GENESIS)?.try_into().expect("genesis"),
                interface: self.interface,
                executable: policy.code_hash().as_slice().try_into()?,
                transcript,
                seal: Seal { slot: i as u32, offset: 0, placeholder: 65, minimum: 65, maximum: 65 },
                after: Default::default(),
            });
        }
        Ok(writers)
    }
}
#[cfg(not(feature = "cpc"))]
impl Authority for Review<'_> {
    fn authorize(&self, prep: &Preparation, tx: &TransactionView, writers: &[Writer]) -> Result<()> {
        ensure!(prep == self.prep && prep.network_chain_id == CHAIN && prep.network_genesis_hash == GENESIS);
        ensure!(tx.data().as_slice() == self.tx.data().as_slice() && writers == self.writers()?);
        Ok(())
    }
    fn verify(&self, w: &Writer, r: &Response, tx: &TransactionView) -> Result<()> {
        let i = r.request.writer;
        ensure!(i == w.seal.slot as usize && r.seal == lock(tx, i)?.as_ref());
        let expected = message(tx, i)?;
        ensure!(expected == r.request.digest && recovered(expected, &r.seal)? == self.participants[i]);
        Ok(())
    }
    fn verify_final(&self, prep: &Preparation, tx: &TransactionView) -> Result<()> {
        ensure!(self.prep == prep && tx.data().raw().as_slice() == self.tx.data().raw().as_slice());
        self.ctx.verify_tx(tx, MAX)?;
        Ok(())
    }
}

#[cfg(not(feature = "cpc"))]
pub fn run(
    tx: &TransactionView,
    ctx: &Vm,
    owners: &[[u8; 32]],
    ty: &Value,
    build: &Build,
    preps: &[Preparation],
    source: &Source,
) -> Result<(TransactionView, Value)> {
    let ty = script(ty)?;
    let mut signed: Option<TransactionView> = None;
    let mut first = None;
    let mut logs = vec![];
    for prep in preps {
        let review = Review { tx, ctx, participants: owners, interface: build.interface, prep, ty: &ty };
        let writers = review.writers()?;
        let new = || Session::new(&review, prep, tx, writers.clone());
        ensure!(new()?.finish().is_err());
        let mut bad = writers.clone();
        bad[0].owner[0] ^= 1;
        ensure!(Session::new(&review, prep, tx, bad).is_err());
        if owners.len() == 3 {
            let mut bad = writers.clone();
            bad[2].after.insert(0);
            let error = Session::new(&review, prep, tx, bad).err().context("cycle accepted")?;
            ensure!(error.to_string().contains("cyclic"));
            let mut bad = writers.clone();
            bad[1].seal.slot = 0;
            let error = Session::new(&review, prep, tx, bad).err().context("overlap accepted")?;
            ensure!(error.to_string().contains("overlapping"));
        }
        let mut session = new()?;
        if let Some(old) = first.clone() {
            ensure!(session.submit(old).is_err());
        }
        let waves = if owners.len() == 3 { vec![vec![2], vec![0, 1]] } else { vec![vec![0]] };
        for wave in &waves {
            let requests = session.ready()?;
            ensure!(requests.iter().map(|r| r.writer).collect::<Vec<_>>() == *wave);
            for request in requests.into_iter().rev() {
                let i = request.writer;
                ensure!(message(session.candidate(), i)? == request.digest);
                let seal = match source {
                    Source::Live(keys) => sign(request.digest, &keys[i]),
                    Source::Saved(signed) => lock(signed, i)?.to_vec(),
                };
                let response = Response { request, seal };
                let mut bad = response.clone();
                bad.seal[0] ^= 1;
                ensure!(session.submit(bad).is_err());
                session.submit(response.clone())?;
                ensure!(session.submit(response.clone()).is_err());
                first.get_or_insert(response);
            }
            let saved = serde_json::to_vec(session.responses())?;
            session = new()?.resume(serde_json::from_slice::<Vec<Response>>(&saved)?)?;
        }
        ensure!(session.ready()?.is_empty());
        let mut responses = session.responses().to_vec();
        if owners.len() == 3 {
            responses.swap(1, 2);
            ensure!(new()?.resume(responses.clone())?.finish()?.data().as_slice() == session.candidate().data().as_slice());
            responses.swap(0, 1);
            ensure!(new()?.resume(responses).is_err());
        }
        logs.push(json!({"mode":prep.artifact_assurance,"waves":waves,"digests":session.responses().iter().map(|r|hex0x(&r.request.digest)).collect::<Vec<_>>()}));
        let candidate = session.finish()?;
        if let Some(prior) = signed.as_ref() {
            ensure!(prior.data().as_slice() == candidate.data().as_slice());
        }
        signed = Some(candidate);
    }
    ensure!(logs.len() == 2);
    Ok((signed.context("no modes")?, json!(logs)))
}

#[cfg(not(feature = "cpc"))]
pub fn controls(signed: &TransactionView, source: &Source, archive: &Value) -> Result<Vec<(&'static str, TransactionView)>> {
    let mut tests = vec![("unsigned owner", replace(signed, 0, vec![0; 65])?)];
    if signed.inputs().len() == 2 {
        tests.push(("unsigned peer", replace(signed, 1, vec![0; 65])?));
        let wrong = match source {
            Source::Live(keys) => {
                let sig = sign(message(signed, 2)?, &keys[0]);
                let mut candidate = replace(signed, 2, sig)?;
                for i in 0..2 {
                    candidate = replace(&candidate, i, sign(message(&candidate, i)?, &keys[i]))?;
                }
                candidate
            }
            Source::Saved(_) => view(&archive["wrong_approver"])?,
        };
        ensure!(wrong.data().raw().as_slice() == signed.data().raw().as_slice() && wrong.witnesses().len() == 3);
        for i in 0..2 {
            ensure!(replace(&wrong, i, vec![0; 65])?.witnesses().get(i) == replace(signed, i, vec![0; 65])?.witnesses().get(i));
            ensure!(recovered(message(&wrong, i)?, &lock(&wrong, i)?)? == recovered(message(signed, i)?, &lock(signed, i)?)?);
        }
        ensure!(recovered(message(&wrong, 2)?, &lock(&wrong, 2)?)? == recovered(message(signed, 0)?, &lock(signed, 0)?)?);
        tests.push(("stale owner", replace(signed, 0, lock(&wrong, 0)?.to_vec())?));
        tests.push(("stale peer", replace(signed, 1, lock(&wrong, 1)?.to_vec())?));
        tests.push(("wrong approver", wrong));
    }
    Ok(tests)
}
