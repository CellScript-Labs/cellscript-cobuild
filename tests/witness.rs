//! Inspect the archived ABI separately from signing and consensus replay.
//! Only a declared WitnessArgs slot is decoded as WitnessArgs.
use ckb_testtool::ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

fn bytes(v: &Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}

fn collect<'a>(v: &'a Value, path: &str, records: &mut BTreeMap<String, &'a Value>) {
    match v {
        Value::Object(o) if v["status"]["status"] == "committed" => {
            assert!(o.contains_key("tx"));
            assert!(records.insert(path.to_owned(), v).is_none());
        }
        Value::Object(o) => {
            for (k, item) in o {
                collect(item, &format!("{path}/{k}"), records);
            }
        }
        Value::Array(a) => {
            for (i, item) in a.iter().enumerate() {
                collect(item, &format!("{path}/{i}"), records);
            }
        }
        _ => {}
    }
}

fn shape(raw: &[u8], kind: &str) -> Value {
    match kind {
        "empty" => {
            assert!(raw.is_empty());
            json!({"kind":"empty"})
        }
        "opaque" => {
            assert!(!raw.is_empty());
            json!({"kind":"opaque","bytes":raw.len()})
        }
        "WitnessArgs" => {
            let w = packed::WitnessArgs::from_slice(raw).expect("declared WitnessArgs");
            let len = |v: packed::BytesOpt| v.to_opt().map(|b| b.raw_data().len());
            json!({"kind":"WitnessArgs","lock":len(w.lock()),"input_type":len(w.input_type()),"output_type":len(w.output_type())})
        }
        _ => panic!("unknown witness encoding"),
    }
}

fn positions(input_locks: &[&Value]) -> Vec<usize> {
    input_locks.iter().map(|lock| input_locks.iter().position(|x| x == lock).unwrap()).collect()
}

fn type_groups(inputs: &[&Value], outputs: &[Value]) -> Value {
    let mut scripts = vec![];
    for cell in inputs.iter().copied().chain(outputs) {
        let ty = &cell["type"];
        if !ty.is_null() && !scripts.contains(&ty) {
            scripts.push(ty);
        }
    }
    let mut groups = vec![];
    for script in scripts {
        let positions = |cells: &[&Value]| {
            cells.iter().enumerate().filter_map(|(index, cell)| (&cell["type"] == script).then_some(index)).collect::<Vec<_>>()
        };
        groups.push(json!({"inputs":positions(inputs),"outputs":positions(&outputs.iter().collect::<Vec<_>>())}));
    }
    Value::Array(groups)
}

fn fingerprint(slots: &[Vec<u8>]) -> String {
    // Evidence framing only. The actual signing algorithm is protocol-specific.
    let mut hash = Sha256::new();
    hash.update((slots.len() as u64).to_le_bytes());
    for raw in slots {
        hash.update((raw.len() as u64).to_le_bytes());
        hash.update(raw);
    }
    hex::encode(hash.finalize())
}

#[test]
fn committed_witness_layouts() {
    let profile: Value = serde_json::from_str(include_str!("../docs/witness.json")).unwrap();
    assert_eq!(profile["upstream"], include_str!("../upstream.rev").trim());
    assert_eq!(profile["compiler"], include_str!("../compiler.rev").trim());
    let mut reviewed = 0;
    for file in ["signed.json"] {
        let saved: Value = serde_json::from_slice(&fs::read(format!("docs/{file}")).unwrap()).unwrap();

        let mut records = BTreeMap::new();
        collect(&saved, "", &mut records);
        let by_hash: BTreeMap<_, _> = records.values().map(|r| (r["tx_hash"].as_str().unwrap(), &r["tx"])).collect();
        assert_eq!(by_hash.len(), records.len());
        let entries = profile["files"][file].as_object().unwrap();
        assert_eq!(records.keys().collect::<BTreeSet<_>>(), entries.keys().collect());
        for (path, r) in records {
            let tx = &r["tx"];
            let slots: Vec<_> = tx["witnesses"].as_array().unwrap().iter().map(bytes).collect();
            let expected = &entries[&path];
            let inputs = tx["inputs"].as_array().unwrap();
            assert_eq!(expected["input_count"], inputs.len(), "{path}");
            assert_eq!(expected["sha256"], fingerprint(&slots), "{path}");
            if expected["setup"] == true {
                assert_eq!(slots.len(), inputs.len());
                assert!(slots.iter().all(Vec::is_empty));
                continue;
            }
            let previous: Vec<_> = inputs
                .iter()
                .map(|i| {
                    let out = &i["previous_output"];
                    let prev = by_hash[out["tx_hash"].as_str().unwrap()];
                    let index = usize::from_str_radix(out["index"].as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap();
                    let cell = &prev["outputs"][index];
                    assert!(cell["lock"].is_object());
                    cell
                })
                .collect();
            assert_eq!(expected["type_groups"], type_groups(&previous, tx["outputs"].as_array().unwrap()), "{path}");
            let locks = previous.iter().map(|c| &c["lock"]).collect::<Vec<_>>();
            assert_eq!(expected["lock_group_first"], json!(positions(&locks)), "{path}");
            let layout = expected["slots"].as_array().unwrap();
            assert_eq!(layout.len(), slots.len(), "{path}");
            for (i, (rule, data)) in layout.iter().zip(&slots).enumerate() {
                assert_eq!(*rule, shape(data, rule["kind"].as_str().unwrap()), "{path} witness {i}");
            }
            if path.contains("/original/") {
                let other = &entries[&path.replace("/original/", "/cellscript/")];
                for key in ["input_count", "lock_group_first", "type_groups", "slots"] {
                    assert_eq!(expected[key], other[key], "{path} {key}");
                }
            }
            reviewed += 1;
        }
    }
    assert_eq!(reviewed, 10);
}

#[test]
fn witness_distinctions() {
    let none = packed::WitnessArgs::new_builder().build();
    let empty =
        packed::WitnessArgs::new_builder().output_type(Some(ckb_testtool::ckb_types::bytes::Bytes::new()).pack()).build();
    assert!(shape(none.as_slice(), "WitnessArgs")["output_type"].is_null());
    assert_eq!(shape(empty.as_slice(), "WitnessArgs")["output_type"], 0);
    assert!(packed::WitnessArgs::from_slice(&none.as_slice()[..15]).is_err());
    let a = none.as_slice().to_vec();
    let b = empty.as_slice().to_vec();
    assert_ne!(fingerprint(&[]), fingerprint(&[vec![]]));
    assert_ne!(fingerprint(&[vec![]]), fingerprint(std::slice::from_ref(&a)));
    assert_ne!(fingerprint(&[a.clone(), b.clone()]), fingerprint(&[b.clone(), a.clone()]));
    assert_ne!(fingerprint(&[a.clone(), b.clone()]), fingerprint(&[[a, b].concat()]));
    let x = json!({"code_hash":"same","hash_type":"data2","args":"0x01"});
    let y = json!({"code_hash":"same","hash_type":"data2","args":"0x02"});
    assert_eq!(positions(&[&x, &y, &x]), [0, 1, 0]);
    let a = json!({"type":x});
    let b = json!({"type":y});
    assert_eq!(
        type_groups(&[&a, &b, &a], &[b.clone(), a.clone()]),
        json!([{"inputs":[0,2],"outputs":[1]},{"inputs":[1],"outputs":[0]}])
    );
}
