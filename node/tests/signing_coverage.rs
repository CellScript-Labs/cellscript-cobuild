// SPDX-License-Identifier: MIT
//! Compare transaction identity, message identity and signing authority on recorded receipts.
//! This test uses no private keys and performs no RPC calls.
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{
    Message, Secp256k1, XOnlyPublicKey,
    ecdsa::{RecoverableSignature, RecoveryId},
    schnorr,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    process::Command,
};

type Hash = [u8; 32];
const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
const CKB: &[u8] = b"ckb-default-hash";

fn decode(v: &Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
// Retain only opt-in, test-local inputs. Export the messages that survive
// the pinned receipt and signer checks below.
thread_local! {
    static PREIMAGES: std::cell::RefCell<BTreeMap<Hash, (Vec<u8>,Vec<u8>)>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

fn hash(domain: &[u8], data: &[u8]) -> Hash {
    let digest = blake2b_simd::Params::new().hash_length(32).personal(domain).hash(data).as_bytes().try_into().unwrap();
    if std::env::var_os("GTP_TRANSCRIPT_INPUTS").is_some() {
        PREIMAGES.with_borrow_mut(|map| {
            let pair = (domain.to_vec(), data.to_vec());
            let saved = map.entry(digest).or_insert_with(|| pair.clone());
            assert_eq!(*saved, pair);
        });
    }
    digest
}
fn recover(sig: &[u8], digest: Hash) -> [u8; 33] {
    assert_eq!(sig.len(), 65);
    let sig = RecoverableSignature::from_compact(&sig[..64], RecoveryId::try_from(i32::from(sig[64])).unwrap()).unwrap();
    Secp256k1::verification_only().recover_ecdsa(&Message::from_digest(digest), &sig).unwrap().serialize()
}
fn check_secp(lock: &packed::Script, sig: &[u8], digest: Hash) {
    assert_eq!(lock.args().raw_data().as_ref(), &hash(CKB, &recover(sig, digest))[..20]);
}

fn parents<'a>(v: &'a Value, out: &mut BTreeMap<&'a str, &'a Value>) {
    if let Some(id) = v["tx_hash"].as_str().filter(|_| v["tx"].is_object()) {
        assert_eq!(v["status"]["status"], "committed");
        assert!(out.insert(id, &v["tx"]).is_none());
    } else if let Some(items) = v.as_array() {
        for item in items {
            parents(item, out)
        }
    } else if let Some(items) = v.as_object() {
        for item in items.values() {
            parents(item, out)
        }
    }
}

struct Input<'a> {
    cell: packed::CellOutput,
    data: &'a Value,
}
struct Trial<'a> {
    id: Hash,
    inputs: Vec<Input<'a>>,
    witnesses: Vec<Option<Vec<u8>>>,
}
impl<'a> Trial<'a> {
    fn resolve(tx: &Value, id: Hash, sources: &BTreeMap<&str, &'a Value>) -> Self {
        let inputs = tx["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|input| {
                let out = &input["previous_output"];
                let parent = sources[out["tx_hash"].as_str().unwrap()];
                let i = usize::from_str_radix(out["index"].as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap();
                let cell: ckb_jsonrpc_types::CellOutput = serde_json::from_value(parent["outputs"][i].clone()).unwrap();
                Input { cell: cell.into(), data: &parent["outputs_data"][i] }
            })
            .collect();
        let witnesses = tx["witnesses"].as_array().unwrap().iter().map(|v| (!v.is_null()).then(|| decode(v))).collect();
        Self { id, inputs, witnesses }
    }
    fn lock(&self, i: usize) -> packed::Script {
        self.inputs[i].cell.lock()
    }
    fn slot(&self, i: usize) -> &[u8] {
        self.witnesses[i].as_deref().expect("selected witness must be supplied")
    }
    fn heads(&self) -> Vec<usize> {
        (0..self.inputs.len()).filter(|&i| !(0..i).any(|j| self.lock(j) == self.lock(i))).collect()
    }
    fn tail(&self, head: usize) -> impl Iterator<Item = usize> + '_ {
        (head + 1..self.witnesses.len()).filter(move |&i| i >= self.inputs.len() || self.lock(i) == self.lock(head))
    }
    fn base(&self, mut data: Vec<u8>) -> Vec<u8> {
        data.extend(self.id);
        for input in &self.inputs {
            data.extend(input.cell.as_slice());
            append(&mut data, &decode(input.data));
        }
        data
    }
    fn ordinary(&self, head: usize) -> Hash {
        let args = packed::WitnessArgs::from_slice(self.slot(head)).unwrap();
        let seal = args.lock().to_opt().unwrap().raw_data();
        let first = args.as_builder().lock(Some(Bytes::from(vec![0; 65])).pack()).build();
        let mut pre = self.id.to_vec();
        for w in std::iter::once(first.as_slice()).chain(self.tail(head).map(|i| self.slot(i))) {
            pre.extend((w.len() as u64).to_le_bytes());
            pre.extend(w);
        }
        let digest = hash(CKB, &pre);
        check_secp(&self.lock(head), &seal, digest);
        digest
    }
    fn pq(&self, domain: &[u8], head: usize) -> Hash {
        let first = packed::WitnessArgs::from_slice(self.slot(head)).unwrap();
        let mut pre = self.base(vec![]);
        append(&mut pre, first.input_type().as_slice());
        append(&mut pre, first.output_type().as_slice());
        for i in self.tail(head) {
            append(&mut pre, self.slot(i))
        }
        hash(domain, &pre)
    }
    // Sensitivity of the message only. Any edited signature must still pass a separate verifier.
    fn pq_controls(&mut self, domain: &[u8], head: usize, expected: Hash) {
        assert_eq!(self.pq(domain, head), expected);
        let args = packed::WitnessArgs::from_slice(self.slot(head)).unwrap();
        let fields = args.clone().as_builder();
        assert_eq!(args.output_type().to_opt().unwrap().raw_data().len(), 0);
        let original = self.witnesses[head].take();
        self.witnesses[head] = Some(fields.clone().lock(packed::BytesOpt::default()).build().as_slice().to_vec());
        assert_eq!(self.pq(domain, head), expected);
        self.witnesses[head] = Some(fields.output_type(packed::BytesOpt::default()).build().as_slice().to_vec());
        assert_ne!(self.pq(domain, head), expected);
        self.witnesses[head] = original;
        for i in 0..self.witnesses.len() {
            if i == head {
                continue;
            }
            // Keep the other group's table well formed by editing a byte within its lock.
            let offset = if self.heads().contains(&i) {
                assert!(packed::WitnessArgs::from_slice(self.slot(i)).unwrap().lock().to_opt().unwrap().raw_data().len() > 1);
                21
            } else {
                0
            };
            self.witnesses[i].as_mut().unwrap()[offset] ^= 1;
            let changed = self.pq(domain, head) != expected;
            self.witnesses[i].as_mut().unwrap()[offset] ^= 1;
            let covered = i >= self.inputs.len() || self.lock(i) == self.lock(head);
            assert_eq!(changed, covered);
        }
    }
}
fn append(data: &mut Vec<u8>, field: &[u8]) {
    data.extend(u32::try_from(field.len()).unwrap().to_le_bytes());
    data.extend(field);
}
fn raw(tx: &Value) -> packed::RawTransaction {
    let mut body = tx.clone();
    body["witnesses"] = json!([]);
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(body).unwrap();
    let p: packed::Transaction = rpc.into();
    p.raw()
}
fn word(data: &[u8]) -> usize {
    u32::from_le_bytes(data.try_into().unwrap()) as usize
}
fn table<const N: usize>(bytes: &[u8]) -> [&[u8]; N] {
    assert_eq!(word(&bytes[..4]), bytes.len());
    let start = |i: usize| if i == N { bytes.len() } else { word(&bytes[4 + i * 4..8 + i * 4]) };
    assert_eq!(start(0), 4 * (N + 1));
    std::array::from_fn(|i| &bytes[start(i)..start(i + 1)])
}

// The selected Co-Build profiles contain one extra witness and at most one message.
fn co_build(t: &Trial) -> Hash {
    let mut message = None;
    for head in t.heads() {
        let w = t.slot(head);
        match word(&w[..4]) {
            0xff000001 => {
                let [m, s] = table::<2>(&w[4..]);
                assert_eq!(s.len(), 69);
                assert!(message.replace(m).is_none())
            }
            0xff000002 => assert_eq!(table::<1>(&w[4..])[0].len(), 69),
            _ => panic!("unexpected witness codec"),
        }
    }
    let mut pre = t.base(message.unwrap_or_default().to_vec());
    assert_eq!(t.witnesses.len(), t.inputs.len() + 1);
    append(&mut pre, t.slot(t.inputs.len()));
    let domain = if message.is_some() { b"ckb-tcob-sighash" } else { b"ckb-tcob-sgohash" };
    let digest = hash(domain, &pre);
    for i in t.heads() {
        check_secp(&t.lock(i), t.slot(i).last_chunk::<65>().unwrap(), digest)
    }
    digest
}

fn segment(t: &Trial, tx: &Value, i: usize) -> Hash {
    let r = raw(tx);
    let w = t.slot(i + 1);
    assert_eq!(word(&w[..4]), 0xff000003);
    let [ni, no, nd, nh, m, seals] = table::<6>(&w[4..]);
    assert_eq!([word(ni), word(no), word(nd), word(nh)], [1, 1, if i == 0 { r.cell_deps().len() } else { 0 }, 0]);
    let [lock, s] = table::<2>(table::<1>(seals)[0]);
    assert_eq!(lock, t.lock(i).calc_script_hash().as_slice());
    assert_eq!(word(&s[..4]), 65);
    let mut pre = m.to_vec();
    pre.extend(ni);
    pre.extend(r.inputs().get(i).unwrap().as_slice());
    pre.extend(t.inputs[i].cell.as_slice());
    append(&mut pre, &decode(t.inputs[i].data));
    pre.extend(no);
    pre.extend(r.outputs().get(i).unwrap().as_slice());
    pre.extend(r.outputs_data().get(i).unwrap().as_slice());
    pre.extend(nd);
    for dep in r.cell_deps().into_iter().take(word(nd)) {
        pre.extend(dep.as_slice())
    }
    pre.extend(nh);
    let digest = hash(b"ckb-tcob-otxhash", &pre);
    check_secp(&t.lock(i), &s[4..], digest);
    digest
}

fn channel_body(tx: &Value) -> Hash {
    let body = raw(tx).as_builder().cell_deps(packed::CellDepVec::default()).build();
    hash(CKB, body.as_slice())
}

fn channel(t: &Trial, tx: &Value, name: &str, people: &Value) -> Hash {
    let w = t.slot(0);
    let args = t.lock(0).args().raw_data();
    let digest = if name == "revoked" {
        let r = raw(tx);
        let mut pre = r.outputs().get(0).unwrap().as_slice().to_vec();
        pre.extend(r.outputs_data().get(0).unwrap().as_slice());
        pre.extend(&args[..28]);
        pre.extend(&w[17..25]);
        hash(CKB, &pre)
    } else {
        channel_body(tx)
    };
    if matches!(name, "partial" | "close") {
        let key = recover(w.last_chunk::<65>().unwrap(), digest);
        assert_eq!(key.as_slice(), decode(&people[usize::from(name == "close")]));
    } else {
        assert!(matches!(name, "funded" | "second" | "revoked"));
        let tail = w.last_chunk::<96>().unwrap();
        assert_eq!(&hash(CKB, &tail[..32])[..20], &args[..20]);
        let pk = XOnlyPublicKey::from_slice(&tail[..32]).unwrap();
        Secp256k1::verification_only().verify_schnorr(&schnorr::Signature::from_slice(&tail[32..]).unwrap(), &digest, &pk).unwrap();
    }
    digest
}

#[test]
fn same_body_distinct_messages_distinct_seals() {
    let saved: Value = serde_json::from_str(include_str!("../../docs/signed.json")).unwrap();
    let mut sources = BTreeMap::new();
    parents(&saved, &mut sources);
    for name in ["original", "cellscript"] {
        let arm = &saved[name];
        let mut digests = BTreeSet::new();
        let original = raw(&arm["mint"]["tx"]);
        for step in ["mint", "resigned_message", "resigned_extra"] {
            let tx = &arm[step]["tx"];
            assert_eq!(raw(tx).as_slice(), original.as_slice());
            let trial = Trial::resolve(tx, hash(CKB, original.as_slice()), &sources);
            assert_eq!(trial.heads(), [0, 1]);
            let digest = co_build(&trial);
            assert!(digests.insert(digest));
            if step != "mint" {
                for i in [0, 1] {
                    let prior = decode(&arm["mint"]["tx"]["witnesses"][i]);
                    let key = recover(prior.last_chunk::<65>().unwrap(), digest);
                    assert_ne!(&hash(CKB, &key)[..20], trial.lock(i).args().raw_data().as_ref());
                }
            }
        }
        assert_eq!(digests.len(), 3);
    }
}

fn load(slug: &str, rev: &str, file: &str, expected: &str) -> Value {
    let path = format!("docs/{file}");
    let repo = format!("cellscript-{slug}");
    let result = if let Some(root) = std::env::var_os("GTP_CHECKOUTS") {
        Command::new("git").current_dir(Path::new(&root).join(&repo)).args(["show", &format!("{rev}:{path}")]).output()
    } else {
        let url = format!("https://raw.githubusercontent.com/CellScript-Labs/{repo}/{rev}/{path}");
        Command::new("curl").args(["-q", "--fail", "--silent", "--show-error", "--max-time", "60", "--retry", "2", &url]).output()
    }
    .unwrap();
    assert!(result.status.success(), "{repo}/{path} {}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(hex::encode(Sha256::digest(&result.stdout)), expected);
    let data: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["revision"], include_str!("../ckb.rev").trim());
    data
}

#[test]
#[ignore = "reads pinned independent receipts from GTP_CHECKOUTS or public GitHub"]
fn compare_ten_projects() {
    let manifest: Value = serde_json::from_str(include_str!("../../docs/signing-corpus.json")).unwrap();
    let mut totals = BTreeMap::<&str, usize>::new();
    let mut hashes = BTreeSet::new();
    assert_eq!(manifest.as_object().unwrap().len(), 10);
    let mut digest_uses = BTreeMap::<Hash, BTreeSet<Hash>>::new();
    let mut revocations = BTreeSet::new();
    let mut revocation_locks = BTreeSet::new();
    let mut shared = vec![];
    let mut vectors = Vec::new();
    let standard_code = decode(&json!(SECP));
    for (slug, project) in manifest.as_object().unwrap() {
        for (file, pin) in project["receipts"].as_object().unwrap() {
            let data = load(slug, project["implementation"].as_str().unwrap(), file, pin["sha256"].as_str().unwrap());
            let mut sources = BTreeMap::new();
            parents(&data, &mut sources);
            for entry in pin["application"].as_array().unwrap() {
                let path = entry.as_str().unwrap();
                let step = path.rsplit('/').next().unwrap();
                let receipt = data.pointer(path).unwrap();
                let id: Hash = decode(&receipt["tx_hash"]).try_into().unwrap();
                assert!(hashes.insert(id));
                let tx = &receipt["tx"];
                assert_eq!(sources[receipt["tx_hash"].as_str().unwrap()], tx);
                let omitted = slug == "rgbpp" && step == "deployment";
                if omitted {
                    assert!(tx["outputs_data"].as_array().unwrap().iter().any(Value::is_null));
                } else {
                    assert_eq!(hash(CKB, raw(tx).as_slice()), id);
                }
                let mut t = Trial::resolve(tx, id, &sources);
                let mut groups = vec![];
                let mut co_build_message = None;
                let mut signers = BTreeMap::<Hash, BTreeSet<Vec<u8>>>::new();
                for (index, head) in t.heads().into_iter().enumerate() {
                    let lock = t.lock(head);
                    let (kind, msg) = if lock.code_hash().as_slice() == standard_code {
                        assert_eq!(lock.hash_type().as_slice(), [0]);
                        ("ordinary", Some(t.ordinary(head)))
                    } else {
                        match slug.as_str() {
                            "cobuild" if step == "settlement" => ("otx", Some(segment(&t, tx, head))),
                            "cobuild" => ("co-build", Some(*co_build_message.get_or_insert_with(|| co_build(&t)))),
                            "fiber" => {
                                let digest = channel(&t, tx, step, &data["participants"]);
                                if step == "funded" {
                                    let arm = &data[path.split('/').nth(1).unwrap()];
                                    let alt = &arm["reordered"]["tx"];
                                    let mut reversed = tx.clone();
                                    reversed["cell_deps"].as_array_mut().unwrap().reverse();
                                    assert_eq!(reversed, *alt);
                                    assert_ne!(hash(CKB, raw(alt).as_slice()), id);
                                    assert_eq!(channel_body(alt), digest);
                                }
                                ("channel", Some(digest))
                            }
                            "quantum-resistant-lock" | "mldsa-falcon" => {
                                let domain: &[u8] = match (slug.as_str(), file.as_str()) {
                                    ("quantum-resistant-lock", _) => b"ckb-sphincs+-msg",
                                    (_, "signed-falcon.json") => b"ckb-falcon-msg",
                                    _ => b"ckb-mldsa-msg",
                                };
                                let digest = decode(&receipt["messages"][index]).try_into().unwrap();
                                t.pq_controls(domain, head, digest);
                                ("message-all", Some(digest))
                            }
                            "ickb" if step == "filled" => ("order", None),
                            "nervina-dex" if head == 0 && matches!(step, "filled" | "cancelled") => ("order", None),
                            "rgbpp" if head == 1 && step == "released" => ("proof", None),
                            "perun" if matches!(step, "funded" | "closed") => ("channel-state", None),
                            _ => panic!("unclassified {slug} {file} {path} {head}"),
                        }
                    };
                    *totals.entry(kind).or_default() += 1;
                    if let Some(d) = msg {
                        digest_uses.entry(d).or_default().insert(id);
                        if slug == "fiber" && step == "revoked" {
                            revocations.insert(id);
                            revocation_locks.insert(lock.calc_script_hash().as_slice().to_vec());
                        }
                        assert!(signers.entry(d).or_default().insert(lock.args().raw_data().to_vec()));
                    }
                    let members: Vec<_> = (0..t.inputs.len()).filter(|&i| t.lock(i) == lock).collect();
                    groups.push(json!({
                        "head":head, "inputs":members, "lock":hex::encode(lock.calc_script_hash().as_slice()),
                        "kind":kind, "message":msg.map(hex::encode)
                    }));
                }
                if signers.values().any(|v| v.len() > 1) {
                    shared.push(format!("{slug}/{file}{path}"))
                }
                vectors.push(json!({"project":slug,"source":format!("{file}{path}"),"raw_recomputed":!omitted,"tx_hash":receipt["tx_hash"],"groups":groups}));
            }
        }
    }
    assert_eq!(hashes.len(), 91);
    assert_eq!(shared.len(), 9);
    assert_eq!(digest_uses.len(), 98);
    assert_eq!(revocations.len(), 2);
    assert_eq!(revocation_locks.len(), 2);
    let spanning: Vec<_> = digest_uses.values().filter(|s| s.len() > 1).collect();
    assert_eq!(spanning, [&revocations]);
    let observed = json!({"groups":totals,"same_digest_distinct_lock_args":shared,"transactions":vectors});
    println!(
        "Lock groups {}. Same digest for distinct Lock arguments in {} transactions.",
        observed["groups"],
        observed["same_digest_distinct_lock_args"].as_array().unwrap().len()
    );
    assert_eq!(observed["transactions"].as_array().unwrap().iter().filter(|row| row["raw_recomputed"] == true).count(), 87);
    let expected: Value = serde_json::from_str(include_str!("../../docs/signing-coverage.json")).unwrap();
    assert_eq!(observed["groups"], expected["groups"]);
    assert_eq!(observed["same_digest_distinct_lock_args"], expected["same_digest_distinct_lock_args"]);
    assert_eq!(observed["transactions"].as_array().unwrap().len(), expected["transactions"].as_array().unwrap().len());
    for (actual, pin) in observed["transactions"].as_array().unwrap().iter().zip(expected["transactions"].as_array().unwrap()) {
        assert_eq!(actual, pin)
    }
    if let Some(path) = std::env::var_os("GTP_TRANSCRIPT_INPUTS") {
        let rows: Vec<_> = PREIMAGES.with_borrow(|map| {
            digest_uses
                .keys()
                .map(|digest| {
                    let (domain, bytes) = &map[digest];
                    json!({"digest":hex::encode(digest),"personalization":hex::encode(domain),"preimage":hex::encode(bytes)})
                })
                .collect()
        });
        assert_eq!(rows.len(), 98);
        std::fs::write(path, serde_json::to_vec(&rows).unwrap()).unwrap();
    }
}
