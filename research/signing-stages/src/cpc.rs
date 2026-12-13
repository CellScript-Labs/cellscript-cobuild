// SPDX-License-Identifier: MIT
//! A native single-Cell policy. No historical Co-Build codec or application keys.
use super::*;
use cellscript_ckb_adapter::{
    ProtocolBundleLiveCellObservation, ProtocolBundleMaterializationEvidence as Materialization,
    signing::{
        Authority, Read, Request, Response, Seal, Session, Transcript, Writer,
        cpc::{Member, Plan, Policy, Rotation, Transition},
    },
};
use secp256k1::{Keypair, XOnlyPublicKey, schnorr::Signature};
use session::{lock, message, recovered, replace, sign};
use std::collections::BTreeSet;

mod controls;
mod extension;

type Hash = [u8; 32];
const PIN: &str = include_str!("../cpc/optimized.rev");
const REFRAMED: &str = include_str!("../cpc/reframed.rev");
const ORIGINAL: &str = include_str!("../cpc/compiler.rev");
const WIDTHS: [&[u32]; 5] = [&[65], &[65, 96], &[96, 65], &[65, 96, 65, 96], &[65, 96]];
const STEPS: [&str; 5] = ["initialize", "migrate", "hybrid", "rotate", "exercise"];

// First key pays the ordinary Lock. Key 1 retires. The hybrid pairs are 5,2 and 3,4.
fn owner(index: usize, secret: &SecretKey) -> Hash {
    let key = secret.public_key(&Secp256k1::new());
    match index {
        2 | 4 => ckb_hash(&key.x_only_public_key().0.serialize()),
        _ => ckb_hash(&key.serialize()),
    }
}
fn id(mut h: Hash) -> Hash {
    h[20..].fill(0);
    h
}
fn decode(bytes: &[u8]) -> Result<Policy> {
    ensure!(bytes.len() == 88, "wrong policy width");
    let word = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let (version, revision, mask) = (word(0), word(8), word(16));
    ensure!(version == 1 && matches!(mask, 1..=3), "unsupported policy version or algorithm");
    let e: Hash = bytes[24..56].try_into()?;
    let s: Hash = bytes[56..].try_into()?;
    ensure!(id(e) == e && id(s) == s && (mask == 1) == (s == [0; 32]) && (mask == 2) == (e == [0; 32]), "noncanonical policy key");
    let verifier: Hash = decode_hex(AUTH)?.try_into().unwrap();
    let mut members = vec![];
    if mask != 2 {
        members.push(Member { algorithm: 0, key: e, verifier, seal_bytes: 65 });
    }
    if mask != 1 {
        members.push(Member { algorithm: 7, key: s, verifier, seal_bytes: 96 });
    }
    Ok(Policy { revision, members })
}

fn state(step: usize, owners: &[Hash]) -> Vec<u8> {
    let (mask, e, s) = match step {
        0 => (1u64, id(owners[1]), [0; 32]),
        1 => (2, [0; 32], id(owners[2])),
        2 => (3, id(owners[5]), id(owners[2])),
        _ => (3, id(owners[3]), id(owners[4])),
    };
    [1u64.to_le_bytes().as_slice(), &(step as u64).to_le_bytes(), &mask.to_le_bytes(), &e, &s].concat()
}

// Independent preimage reconstruction. Witnesses belong to the spending
// Lock. The CPC signs the complete raw transaction under the current Type.
fn digest(tx: &TransactionView, ty: &packed::Script) -> Hash {
    let mut result = [0; 32];
    let mut hash = blake2b_ref::Blake2bBuilder::new(32).personal(b"cs-cpc-auth-v1").build();
    hash.update(ty.calc_script_hash().as_slice());
    hash.update(tx.data().raw().as_slice());
    hash.finalize(&mut result);
    result
}
fn proof(algorithm: u32, hash: Hash, secret: &SecretKey) -> Result<Vec<u8>> {
    let secp = Secp256k1::new();
    match algorithm {
        0 => Ok(sign(hash, secret)),
        7 => {
            let pair = Keypair::from_secret_key(&secp, secret);
            let public = pair.x_only_public_key().0.serialize();
            let sig = secp.sign_schnorr_no_aux_rand(&hash, &pair);
            Ok([public.as_slice(), sig.as_ref()].concat())
        }
        _ => bail!("unknown verifier"),
    }
}
fn check(member: &Member, hash: Hash, seal: &[u8]) -> Result<()> {
    ensure!(member.verifier.as_slice() == decode_hex(AUTH)? && seal.len() == member.seal_bytes as usize);
    let key = match member.algorithm {
        0 => recovered(hash, seal)?,
        7 => {
            ensure!(seal.len() == 96);
            let public = XOnlyPublicKey::from_byte_array(seal[..32].try_into()?)?;
            let signature = Signature::from_byte_array(seal[32..].try_into()?);
            Secp256k1::new().verify_schnorr(&signature, &hash, &public)?;
            ckb_hash(&public.serialize())
        }
        _ => bail!("unknown algorithm"),
    };
    ensure!(id(key) == member.key, "policy signer mismatch");
    Ok(())
}

fn unsigned(build: &Build, deployment: &Value, parent: &Value, ty: &Value, step: usize, owners: &[Hash]) -> Result<TransactionView> {
    let hash = committed_transaction_hash(deployment)?;
    let deps = vec![dep(BASE, 1), dep(BASE, 3), dep(hash, 0), dep(hash, 1)];
    let mut out = output(UNIT, &wallet(&owners[0]));
    out["type"] = ty.clone();
    let inputs = [input(parent, if step == 0 { 2 } else { 0 })];
    let entry = build.entry(ty, step == 0)?;
    let witnesses = [65, [65, 161, 161, 322, 161][step]]
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            let w = packed::WitnessArgs::new_builder()
                .lock(Some(Bytes::from(vec![0; n])).pack())
                .input_type((i == 0).then(|| Bytes::from(entry.clone())).pack())
                .build();
            hex0x(w.as_slice())
        })
        .collect();
    view(&transaction(&inputs, vec![out], vec![hex0x(&state(step, owners))], deps, witnesses, vec![])?)
}

struct Review<'a> {
    ctx: &'a Vm,
    build: &'a Build,
    prep: &'a Preparation,
    materialization: &'a Materialization,
    unsigned: &'a TransactionView,
    script: packed::Script,
    owners: &'a [Hash],
    step: usize,
    placeholders: &'a [u32],
}
impl Review<'_> {
    fn plan(&self) -> Result<Plan> {
        let tx = self.unsigned;
        let out_point = tx.inputs().get(0).context("policy input")?.previous_output();
        let (output, data) = self.ctx.get_cell(&out_point).context("policy predecessor")?;
        ensure!(output.lock() == script(&wallet(&self.owners[0]))?);
        ensure!(self.script.code_hash().as_slice() == ckb_hash(&self.build.elf));
        ensure!(self.prep.network_chain_id == CHAIN && self.prep.network_genesis_hash == GENESIS);
        ensure!(tx.outputs_data().get(0).context("output data")?.raw_data().as_ref() == state(self.step, self.owners));
        if self.step == 0 {
            ensure!(
                output.type_().is_none()
                    && out_point.tx_hash().as_slice() == self.script.args().raw_data().as_ref()
                    && u32::from(out_point.index()) == 2
            );
        } else {
            ensure!(data.as_ref() == state(self.step - 1, self.owners));
        }
        let (_, verifier) = self.ctx.get_cell(&tx.cell_deps().get(2).context("auth dep")?.out_point()).context("auth")?;
        ensure!(ckb_hash_hex(&verifier) == AUTH);
        let input = ProtocolBundleLiveCellObservation { out_point, output, data };
        let transition = Transition {
            policy_type: &self.script,
            placeholders: self.placeholders,
            rotation: Some(Rotation { from: 0, to: 7 }),
            interface: self.build.interface,
            materialization: self.materialization,
            input: &input,
        };
        let plan = transition.resolve(self.prep, tx, decode)?;
        ensure!(plan.approvals.iter().map(|m| m.seal_bytes).eq(WIDTHS[self.step].iter().copied()));
        for m in &plan.approvals {
            self.key_index(m)?;
        }
        Ok(plan)
    }
    fn key_index(&self, m: &Member) -> Result<usize> {
        let i = self.owners.iter().position(|k| id(*k) == m.key).context("unavailable key")?;
        ensure!(matches!((i, m.algorithm), (1 | 3 | 5, 0) | (2 | 4, 7)));
        Ok(i)
    }
    fn writers(&self) -> Result<Vec<Writer>> {
        let tx = self.unsigned;
        let mut writers = self.plan()?.writers;
        let first = tx.witnesses().get(0).unwrap().raw_data();
        let prefix = [tx.hash().as_slice(), &(first.len() as u64).to_le_bytes(), &first].concat();
        writers.push(Writer {
            owner: self.owners[0],
            verifier: decode_hex(SECP)?.try_into().unwrap(),
            policy: script(&wallet(&self.owners[0]))?.calc_script_hash().unpack(),
            replay_context: decode_hex(GENESIS)?.try_into().unwrap(),
            interface: self.build.interface,
            executable: decode_hex(SECP)?.try_into().unwrap(),
            transcript: Transcript {
                personalization: b"ckb-default-hash".to_vec(),
                prefix,
                reads: vec![Read::FramedWitness { slot: 1 }],
                suffix: vec![],
            },
            seal: Seal { slot: 0, offset: 0, placeholder: 65, minimum: 65, maximum: 65 },
            after: Default::default(),
        });
        Ok(writers)
    }
    fn respond(&self, request: Request, source: &Source) -> Result<Response> {
        let i = request.writer;
        let plan = self.plan()?;
        let seal = match source {
            Source::Live(keys) => match plan.approvals.get(i) {
                Some(m) => proof(m.algorithm, request.digest, &keys[self.key_index(m)?])?,
                None => sign(request.digest, &keys[0]),
            },
            Source::Saved(tx) => extract(tx, &plan.approvals, i)?,
        };
        Ok(Response { request, seal })
    }
}
fn extract(tx: &TransactionView, approvals: &[Member], i: usize) -> Result<Vec<u8>> {
    if i == approvals.len() {
        return Ok(lock(tx, 0)?.to_vec());
    }
    let m = approvals.get(i).context("unknown member")?;
    let offset = approvals[..i].iter().map(|m| m.seal_bytes as usize).sum::<usize>();
    let bytes = lock(tx, 1)?;
    Ok(bytes.get(offset..offset + m.seal_bytes as usize).context("seal extent")?.to_vec())
}

impl Authority for Review<'_> {
    fn authorize(&self, prep: &Preparation, tx: &TransactionView, writers: &[Writer]) -> Result<()> {
        ensure!(prep == self.prep && tx.data().as_slice() == self.unsigned.data().as_slice());
        ensure!(writers == self.writers()?, "CPC plan mismatch");
        Ok(())
    }
    fn verify(&self, w: &Writer, r: &Response, tx: &TransactionView) -> Result<()> {
        if w.seal.slot == 0 {
            ensure!(lock(tx, 0)?.as_ref() == r.seal);
            ensure!(r.request.digest == message(tx, 0)? && recovered(r.request.digest, &r.seal)? == self.owners[0]);
        } else {
            let hash = digest(tx, &self.script);
            ensure!(r.request.digest == hash);
            check(&self.plan()?.approvals[r.request.writer], hash, &r.seal)?;
        }
        Ok(())
    }
    fn verify_final(&self, prep: &Preparation, tx: &TransactionView) -> Result<()> {
        ensure!(prep == self.prep && tx.data().raw().as_slice() == self.unsigned.data().raw().as_slice());
        let plan = self.plan()?;
        for (i, member) in plan.approvals.iter().enumerate() {
            check(member, digest(tx, &self.script), &extract(tx, &plan.approvals, i)?)?;
        }
        self.ctx.verify_tx(tx, MAX)?;
        Ok(())
    }
}
impl Review<'_> {
    fn execute(&self, source: &Source, stale: &mut Option<Response>) -> Result<(TransactionView, Value)> {
        let plan = self.plan()?;
        let count = plan.approvals.len();
        let out_point = self.unsigned.inputs().get(0).unwrap().previous_output();
        let (output, data) = self.ctx.get_cell(&out_point).context("input")?;
        let mut input = ProtocolBundleLiveCellObservation { out_point, output, data };
        let resolve = |input: &ProtocolBundleLiveCellObservation, rotation| {
            Transition {
                policy_type: &self.script,
                rotation,
                placeholders: self.placeholders,
                materialization: self.materialization,
                interface: self.build.interface,
                input,
            }
            .resolve(self.prep, self.unsigned, decode)
        };
        if self.step == 1 {
            ensure!(resolve(&input, None).is_err());
        }
        let rule = Some(Rotation { from: 0, to: 7 });
        let mut wrong = input.clone();
        wrong.out_point = packed::OutPoint::default();
        ensure!(resolve(&wrong, rule).is_err());
        input.data = Bytes::from(state(self.step, self.owners));
        ensure!(resolve(&input, rule).is_err());
        let new = || Session::new(self, self.prep, self.unsigned, self.writers()?);
        let mut bad = self.writers()?;
        bad[0].verifier[0] ^= 1;
        ensure!(Session::new(self, self.prep, self.unsigned, bad).is_err());
        let mut bad = self.writers()?;
        bad.remove(0);
        ensure!(Session::new(self, self.prep, self.unsigned, bad).is_err());
        let mut live = new()?;
        let mut wrong = self.placeholders.to_vec();
        wrong[0] += 1;
        let bad = Review { placeholders: &wrong, script: self.script.clone(), ..*self };
        ensure!(bad.plan().is_err());
        ensure!(new()?.finish().is_err());
        if let Some(other) = stale.clone() {
            ensure!(live.submit(other).is_err());
        }
        let wave = live.ready()?;
        ensure!(wave.iter().map(|r| r.writer).eq(0..count));
        for request in wave.into_iter().rev() {
            let response = self.respond(request, source)?;
            let mut bad = response.clone();
            bad.seal[0] ^= 1;
            let before = live.candidate().data();
            ensure!(live.submit(bad).is_err() && live.candidate().data().as_slice() == before.as_slice());
            live.submit(response.clone())?;
            ensure!(live.submit(response.clone()).is_err());
            let saved = serde_json::to_vec(live.responses())?;
            live = new()?.resume(serde_json::from_slice::<Vec<Response>>(&saved)?)?;
            *stale = Some(response);
        }
        let mut ready = live.ready()?;
        ensure!(ready.len() == 1 && ready[0].writer == count && ready[0].predecessors.len() == count);
        let request = ready.remove(0);
        let extra = live.candidate().witnesses().get(1).unwrap().raw_data();
        let first = self.unsigned.witnesses().get(0).unwrap().raw_data();
        let expected =
            [self.unsigned.hash().as_slice(), &(first.len() as u64).to_le_bytes(), &first, &(extra.len() as u64).to_le_bytes()]
                .concat();
        ensure!(request.transcript.prefix == expected && request.digest == message(live.candidate(), 0)?);
        let current = live.candidate().data();
        let chunks = request.transcript.chunks(current.as_slice())?;
        ensure!(chunks == [expected.as_slice(), extra.as_ref(), &[]]);
        let wallet = self.respond(request, source)?;
        let mut stale_size = wallet.clone();
        stale_size.request.digest = message(self.unsigned, 0)?;
        ensure!(live.submit(stale_size).is_err());
        ensure!(new()?.submit(wallet.clone()).is_err());
        live.submit(wallet.clone())?;
        ensure!(live.ready()?.is_empty());
        let descriptor = live.responses()[0].request.descriptor.clone();
        let mut reordered = live.responses()[..count].to_vec();
        reordered.reverse();
        reordered.push(wallet.clone());
        let result = new()?.resume(reordered)?.finish()?;
        ensure!(result.data().as_slice() == live.finish()?.data().as_slice());
        let first = &plan.writers[0];
        let log = json!({"mode":self.prep.artifact_assurance, "policy":hex0x(&first.policy),
            "descriptor": descriptor, "context":hex0x(&first.replay_context),
            "members":plan.approvals.iter().map(|m|json!({"algorithm":m.algorithm,"key":hex0x(&m.key),"verifier":hex0x(&m.verifier),"width":m.seal_bytes})).collect::<Vec<_>>(),
            "digest":hex0x(&digest(&result,&self.script)),"wallet":hex0x(&wallet.request.digest)});
        Ok((result, log))
    }
}

pub(super) fn run(dir: PathBuf, build: Build, mut ctx: Vm, auth: Vec<u8>) -> Result<()> {
    let mut node = None;
    let mut keys = vec![];
    let mut archive: Value;
    let owners: Vec<Hash>;
    if let Some(path) = std::env::args().nth(1) {
        archive = serde_json::from_slice(&fs::read(path)?)?;
        owners = serde_json::from_value(archive["owners"].clone())?;
        for (i, code) in [&auth, &build.elf].into_iter().enumerate() {
            ensure!(archive["deployment"]["tx"]["outputs_data"][i].is_null());
            archive["deployment"]["tx"]["outputs_data"][i] = json!(hex0x(code));
        }
    } else {
        for _ in 0..6 {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes)?;
            keys.push(SecretKey::from_byte_array(&bytes)?);
        }
        owners = keys.iter().enumerate().map(|(i, k)| owner(i, k)).collect();
        let mut net = start(&dir)?;
        let deployment = deploy(&mut net, [&auth, &build.elf], &owners)?;
        archive = json!({"compiler":PIN.trim(),"elf":ckb_hash_hex(&build.elf),"elf_bytes":build.elf.len(),
            "genesis":GENESIS,"owners":owners,"deployment":deployment,"verifier":AUTH,"node":include_str!("../../../node/ckb.rev").trim()});
        node = Some(net);
    }
    let recorded = match std::env::args().nth(2).as_deref() {
        Some("--original") => ORIGINAL,
        Some("--reframed") => REFRAMED,
        None => PIN,
        _ => anyhow::bail!("unknown CPC receipt series"),
    };
    ensure!(
        archive["compiler"] == recorded.trim()
            && archive["elf"] == ckb_hash_hex(&build.elf)
            && archive["elf_bytes"] == build.elf.len()
    );
    ensure!(
        archive["genesis"] == GENESIS
            && archive["verifier"] == AUTH
            && archive["node"] == include_str!("../../../node/ckb.rev").trim()
    );
    ensure!(owners.len() == 6 && owners.iter().map(|k| id(*k)).collect::<BTreeSet<_>>().len() == 6);
    let deployment = archive["deployment"].clone();
    insert(&mut ctx, &deployment)?;
    let ty = json!({"code_hash":ckb_hash_hex(&build.elf),"hash_type":"data2","args":deployment["tx_hash"]});
    let mut parent = deployment.clone();
    let mut vectors = vec![];
    let mut stale = None;
    for (step, name) in STEPS.into_iter().enumerate() {
        let tx = unsigned(&build, &deployment, &parent, &ty, step, &owners)?;
        if let Some(net) = node.as_ref() {
            check_live(net, &ctx, &tx)?;
        }
        let small = vec![1; WIDTHS[step].len()];
        let compact = replace(&tx, 1, vec![0; small.len()])?;
        ensure!(compact.hash() == tx.hash());
        let delta = WIDTHS[step].iter().sum::<u32>() as usize - small.len();
        ensure!(tx.data().as_slice().len() == compact.data().as_slice().len() + delta);
        let source = if node.is_some() { Source::Live(&keys) } else { Source::Saved(view(&archive[name]["tx"])?) };
        let mut signed: Option<TransactionView> = None;
        let mut logs = vec![];
        for (unsigned, placeholders) in [(&compact, small.as_slice()), (&tx, WIDTHS[step])] {
            let preps = build.prepare(&ctx, &parent, unsigned, &ty, step == 0)?;
            let mut trial = vec![];
            for (prep, materialization) in &preps {
                let review = Review {
                    ctx: &ctx,
                    build: &build,
                    prep,
                    materialization,
                    unsigned,
                    placeholders,
                    script: script(&ty)?,
                    owners: &owners,
                    step,
                };
                let (candidate, log) = review.execute(&source, &mut stale).with_context(|| format!("sign {name}"))?;
                if step == 3 && placeholders == WIDTHS[step] {
                    review.check_extension(&parent, &ty, &source, &candidate)?;
                }
                if let Some(prior) = &signed {
                    ensure!(prior.data().as_slice() == candidate.data().as_slice());
                }
                signed = Some(candidate);
                trial.push(log);
            }
            if !logs.is_empty() {
                ensure!(logs == trial);
            }
            logs = trial;
        }
        ensure!(logs.len() == 2 && logs[0]["mode"] == "compiled-source" && logs[1]["mode"] == "independent");
        let signed = signed.context("signed policy")?;
        let measured = ctx.verify_tx(&signed, MAX)?;
        let groups = groups::measure(&ctx, &signed, &ty, measured, [1, 2, 2, 4, 2][step])?;
        vectors.push(json!({"packed":hex::encode(signed.data().as_slice()),"digest":logs[0]["digest"],
            "descriptor":logs[0]["descriptor"],"operation":if step==0 {1}else{2},"script":hex::encode(script(&ty)?.calc_script_hash().as_slice()),
            "entry":hex::encode(build.entry(&ty,step==0)?)}));
        let exact = rpc(&signed)?;
        controls::Controls { ctx: &ctx, ty: &ty, net: node.as_ref(), source: &source, archive: &mut archive }
            .run(&signed, &parent, step)?;
        if let Some(net) = node.as_mut() {
            archive[name] = commit(net, &exact, name)?;
            archive[name]["sessions"] = json!(logs);
            archive[name]["groups"] = groups.clone();
        }
        ensure!(archive[name]["tx"] == exact && archive[name]["sessions"] == json!(logs) && archive[name]["groups"] == groups);
        ensure!(archive[name]["cycles"] == format!("0x{measured:x}"));
        eprintln!("{name} {measured} cycles");
        parent = archive[name].clone();
        insert(&mut ctx, &parent)?;
    }
    for i in 0..2 {
        archive["deployment"]["tx"]["outputs_data"][i] = Value::Null;
    }
    fs::write(dir.join("vector.json"), serde_json::to_vec(&vectors)?)?;
    fs::write(dir.join("receipt.json"), serde_json::to_string_pretty(&archive)? + "\n")?;
    Ok(())
}
