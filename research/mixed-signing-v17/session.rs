// SPDX-License-Identifier: MIT
//! Application policy for the two-owner native burn. Only the standard
//! wallet may edit the candidate. The original Co-Build seal stays frozen.
use super::*;
use anyhow::{Context, Result, ensure};
use cellscript_artifact_checker::{
    code_origin::SuppliedInputCell,
    transcript::resolved::{self, Profile, Review},
};
use cellscript_ckb_adapter::{
    CkbSdkAcceptance, ProtocolBundleLiveCellObservation as Cell, ProtocolBundleMaterializationEvidence as Evidence,
    ProtocolBundleReadyToSignEvidence as Preparation, protocol_bundle_ready_to_sign_evidence,
    signing::{Authority, RequestTranscript, Response, Seal, SealField, Session, SigningPlan, Writer},
};
use ckb_sdk::CkbRpcClient;
use ckb_types::core::TransactionView;
use secp256k1::{
    Message, Secp256k1,
    ecdsa::{RecoverableSignature, RecoveryId},
};

const STANDARD: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
const EXTERNAL: &str = "0x92cdef0d245f86f388e64a5785a8e220806d5eeec7f8125b16385e58c12d71bd";
fn hash32(data: &[u8]) -> [u8; 32] {
    cellscript::ckb_blake2b256(data)
}

fn recover(seal: &[u8], review: &Review, lock: &packed::Script) -> Result<()> {
    ensure!(seal.len() == 65);
    let signature = RecoverableSignature::from_compact(&seal[..64], RecoveryId::try_from(i32::from(seal[64]))?)?;
    let key = Secp256k1::new().recover_ecdsa(&Message::from_digest(review.digest), &signature)?;
    ensure!(lock.args().raw_data().as_ref() == &hash32(&key.serialize())[..20], "wrong signing key");
    Ok(())
}

fn heads(tx: &TransactionView) -> Result<(Vec<u8>, Vec<u8>)> {
    let w = tx.witnesses();
    ensure!(w.len() == 3);
    let table = packed::WitnessArgs::from_slice(&w.get(0).unwrap().raw_data())?;
    let entry = table.input_type().to_opt().context("missing native entry")?.raw_data();
    ensure!(table.output_type().is_none());
    ensure!(entry == w.get(2).unwrap().raw_data(), "different shared intent");
    let raw = w.get(1).unwrap().raw_data();
    ensure!(raw.len() == 81 && raw[..16] == hex::decode("020000ff4d0000000800000041000000")?);
    Ok((table.lock().to_opt().context("no lock")?.raw_data().to_vec(), raw[16..].to_vec()))
}

struct Burn<'a> {
    approved: &'a TransactionView,
    cells: &'a [Cell],
    writer: Writer,
    reviews: [Review; 2],
}
impl Burn<'_> {
    fn message(&self, tx: &TransactionView, i: usize) -> Result<Review> {
        resolve(tx, self.cells, i)
    }
}

fn resolve(tx: &TransactionView, cells: &[Cell], i: usize) -> Result<Review> {
    let supplied: Vec<_> = cells
        .iter()
        .map(|cell| SuppliedInputCell {
            out_point: cell.out_point.as_slice().try_into().unwrap(),
            output: cell.output.as_slice(),
            data: &cell.data,
        })
        .collect();
    let profile = if i == 0 {
        Profile::SecpSighash {}
    } else {
        Profile::ResolvedInputs { personalization: *b"ckb-tcob-sgohash", message: None }
    };
    Ok(resolved::review(tx.data().as_slice(), &supplied, hash32(cells[i].output.lock().as_slice()), profile)?)
}

impl Authority for Burn<'_> {
    fn authorize(&self, _: &Preparation, unsigned: &TransactionView, writers: &[Writer]) -> Result<()> {
        ensure!(writers == std::slice::from_ref(&self.writer));
        let (standard, external) = heads(unsigned)?;
        ensure!(unsigned.data().as_slice() == self.approved.data().as_slice());
        ensure!(standard == [0; 65]);
        recover(&external, &self.reviews[1], &self.cells[1].output.lock())
    }
    fn verify(&self, writer: &Writer, response: &Response, candidate: &TransactionView) -> Result<()> {
        ensure!(writer == &self.writer && response.request.writer == 0);
        let review = self.message(candidate, 0)?;
        ensure!(review.descriptor == self.reviews[0].descriptor && review.digest == self.reviews[0].digest);
        ensure!(response.request.descriptor == review.descriptor && response.request.message.digest()? == review.digest);
        recover(&response.seal, &review, &self.cells[0].output.lock())
    }
    fn verify_final(&self, _: &Preparation, candidate: &TransactionView) -> Result<()> {
        ensure!(candidate.data().raw().as_slice() == self.approved.data().raw().as_slice());
        let (a, b) = heads(candidate)?;
        for slot in [1, 2] {
            ensure!(candidate.witnesses().get(slot) == self.approved.witnesses().get(slot));
        }
        for (i, seal) in [a, b].iter().enumerate() {
            let review = self.message(candidate, i)?;
            ensure!(review.descriptor == self.reviews[i].descriptor && review.digest == self.reviews[i].digest);
            recover(seal, &review, &self.cells[i].output.lock())?;
        }
        Ok(())
    }
}

pub fn process(tx: &TransactionView, evidence: &Evidence, mode: &str, operation: &str) -> Result<Value> {
    let root = std::path::PathBuf::from(std::env::var("RUN_DIR")?);
    let client = CkbRpcClient::new(&std::env::var("LOCAL_RPC")?);
    let api = CkbSdkAcceptance::new(&client);
    let live = api.verify_protocol_bundle_live_inputs(tx, evidence)?;
    let deps = api.verify_protocol_bundle_live_dependencies(tx, evidence, &live)?;
    let prep = protocol_bundle_ready_to_sign_evidence(tx, evidence, &live, &deps)?;
    let mut cells = vec![];
    for input in tx.inputs() {
        let out_point = input.previous_output();
        let observed = client.get_live_cell(out_point.clone().into(), true)?;
        ensure!(observed.status == "live");
        let cell = observed.cell.context("no input")?;
        let data = cell.data.context("no input data")?;
        let bytes = data.content.into_bytes();
        ensure!(data.hash.as_bytes() == packed::CellOutput::calc_data_hash(&bytes).as_slice());
        cells.push(Cell { out_point, output: cell.output.into(), data: bytes });
    }
    ensure!(cells.len() == 2 && tx.outputs().len() == 2 && tx.outputs_data().len() == 2);
    let target = cells[0].output.type_().to_opt().context("missing receipt")?;
    for (i, cell) in cells.iter().enumerate() {
        let lock = cell.output.lock();
        ensure!(format!("0x{}", hex::encode(lock.code_hash().as_slice())) == [STANDARD, EXTERNAL][i]);
        ensure!(lock.hash_type().as_slice() == [[0], [4]][i]);
        ensure!(cell.output.type_().to_opt().as_ref() == Some(&target));
        let out = tx.output(i).unwrap();
        ensure!(out.lock() == lock && out.type_().is_none() && out.capacity() == cell.output.capacity());
        ensure!(tx.outputs_data().get(i).unwrap().raw_data().as_ref() == b"spent");
    }
    let entry = [b"CSARGv1\0".as_slice(), target.calc_script_hash().as_slice(), &2u32.to_le_bytes()].concat();
    let (standard, external) = heads(tx)?;
    ensure!(standard == [0; 65]);
    ensure!(tx.witnesses().get(2).context("no extra")?.raw_data().as_ref() == entry);
    let reviews = [resolve(tx, &cells, 0)?, resolve(tx, &cells, 1)?];
    for (i, r) in reviews.iter().enumerate() {
        ensure!(r.coverage.group_inputs == [i]);
    }
    let preview_path = root.join(format!("{mode}-preview.json"));
    let preview = json!({"messages":reviews});
    if operation == "preview" {
        ensure!(external == [0; 65]);
        write(&preview_path, &preview);
        return Ok(preview);
    }
    // The whole packed hash changes even when neither message changes.
    // Reconstruct the original bytes before comparing complete reviews.
    let mut slots = tx.witnesses().into_iter().collect::<Vec<_>>();
    let mut raw = slots[1].raw_data().to_vec();
    raw[16..].fill(0);
    slots[1] = raw.pack();
    let blank = tx.as_advanced_builder().set_witnesses(slots).build();
    let blank_hash = hex::encode(hash32(blank.data().as_slice()));
    let mut expected = preview;
    for i in 0..2 {
        ensure!(reviews[i].packed_hash != blank_hash);
        expected["messages"][i]["packed_hash"] = json!(blank_hash);
    }
    ensure!(expected == serde_json::from_slice::<Value>(&fs::read(preview_path)?)?);
    let lock_hash = hash32(cells[0].output.lock().as_slice());
    let writer = Writer {
        owner: lock_hash,
        verifier: cells[0].output.lock().code_hash().unpack(),
        policy: hash32(&entry),
        replay_context: tx.hash().unpack(),
        interface: hash32(b"ckb-secp256k1-blake160-sighash-all"),
        executable: cells[0].output.lock().code_hash().unpack(),
        transcript: SigningPlan::Lock { lock_hash, profile: Profile::SecpSighash {} },
        seal: Seal { field: SealField::Lock {}, slot: 0, offset: 0, placeholder: 65, minimum: 65, maximum: 65 },
        after: Default::default(),
    };
    let policy = Burn { approved: tx, cells: &cells, writer, reviews };
    // Change only the native action to mint. This leaves both the extra
    // and the external signer's digest intact. No wallet request may follow.
    let mut fields = tx.witnesses().into_iter().collect::<Vec<_>>();
    let mut table = fields[0].raw_data().to_vec();
    let opcode = table.len() - 4;
    table[opcode..].copy_from_slice(&1u32.to_le_bytes());
    fields[0] = table.pack();
    let split = tx.as_advanced_builder().set_witnesses(fields).build();
    ensure!(policy.message(&split, 1)?.digest == policy.reviews[1].digest);
    ensure!(policy.message(&split, 0)?.digest != policy.reviews[0].digest);
    let err = policy.authorize(&prep, &split, std::slice::from_ref(&policy.writer)).unwrap_err();
    ensure!(err.to_string() == "different shared intent");
    let start = || Session::with_inputs(&policy, &prep, tx, &cells, vec![policy.writer.clone()]);
    let mut session = start()?;
    ensure!(session.ready()?.len() == 1);
    let req = session.ready()?.remove(0);
    let RequestTranscript::Lock(coverage) = &req.transcript else { anyhow::bail!("expected resolved coverage") };
    ensure!(coverage.as_ref() == &policy.reviews[0].coverage);
    ensure!(req.descriptor == policy.reviews[0].descriptor && req.message.digest()? == policy.reviews[0].digest);
    let record = json!({"request":req,"commitment":req.commitment()?,"messages":policy.reviews});
    let request = root.join(format!("{mode}-request.json"));
    if operation == "request" {
        write(&request, &record);
        return Ok(record);
    }
    let stored: Value = serde_json::from_slice(&fs::read(request)?)?;
    ensure!(stored == record);
    let other = if mode == "developer" { "architect" } else { "developer" };
    let path = root.join(format!("{mode}.checkpoint"));
    let accepted = root.join(format!("{mode}-accepted.json"));
    if operation == "finish" {
        let seal = fs::read(root.join("approved.seal"))?;
        let data = fs::read(root.join(format!("{other}-request.json")))?;
        let foreign: Value = serde_json::from_slice(&data)?;
        let foreign = serde_json::from_value(foreign["request"].clone())?;
        ensure!(session.submit(Response { request: foreign, seal: seal.clone() }).is_err());
        ensure!(session.candidate().data().as_slice() == tx.data().as_slice());
        let mut bad = seal.clone();
        bad[0] ^= 1;
        ensure!(session.submit(Response { request: req.clone(), seal: bad }).is_err());
        ensure!(session.candidate().data().as_slice() == tx.data().as_slice());
        session.submit(Response { request: req, seal })?;
        let checkpoint = session.checkpoint()?;
        let signed = session.finish()?;
        let result = json!({"receipt":signed.receipt(), "packed":hex::encode(signed.transaction().data().as_slice())});
        write(&accepted, &result);
        fs::write(path, checkpoint.bytes)?;
        // Parent retains the commitment over a pipe, separately from the checkpoint.
        println!("checkpoint-{mode} {}", checkpoint.commitment);
        return Ok(result);
    }
    ensure!(operation == "restore");
    let commitment = std::env::var(format!("EXPECTED_{mode}"))?;
    let bytes = fs::read(path)?;
    let alternate = fs::read(root.join(format!("{other}.checkpoint")))?;
    ensure!(start()?.resume(&alternate, &commitment).is_err());
    ensure!(start()?.resume(&bytes, &std::env::var(format!("EXPECTED_{other}"))?).is_err());
    let restored = session.resume(&bytes, &commitment)?.finish()?;
    let mut result: Value = serde_json::from_slice(&fs::read(accepted)?)?;
    ensure!(result["receipt"] == serde_json::to_value(restored.receipt())?);
    ensure!(result["packed"] == hex::encode(restored.transaction().data().as_slice()));
    let checked = api.dry_run_signing_session(&restored, evidence)?.test_tx_pool_accept()?;
    let pool = checked.evidence();
    ensure!(pool.tx_pool_accepted && pool.tx_pool_cycles > 0 && pool.aggregate_dry_run_cycles > 0);
    result["pool"] = serde_json::to_value(pool)?;
    result["checkpoint"] = json!(commitment);
    write(&root.join(format!("{mode}-final.json")), &result);
    Ok(result)
}
