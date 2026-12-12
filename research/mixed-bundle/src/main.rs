// SPDX-License-Identifier: MIT
//! Bind the single real CellScript Type. The original external Locks have their own verification.
use cellscript::{
    package::{
        Lockfile, PackageManager, ResolutionOptions,
        frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    },
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}
fn freeze(path: &Path, network: &Value, source: &str) {
    fs::create_dir_all(path.join("src")).unwrap();
    fs::copy(format!("src/{source}.cell"), path.join("src/main.cell")).unwrap();
    let genesis = network["genesis_hash"].as_str().unwrap();
    fs::write(
        path.join("Cell.toml"),
        format!(
            r#"[package]
name = "cobuild-{source}-receipt"
version = "0.1.0"
edition = "2027"
cellscript_version = "=0.33.0-alpha.2"
entry = "src/main.cell"

[dependencies]

[build]
target = "riscv64-elf"
target_profile = "ckb"

[environments.dev]
chain_id = "ckb_integration_test"
genesis_hash = "{genesis}"
"#
        ),
    )
    .unwrap();
    let mut manager = PackageManager::new(path);
    let manifest = manager.read_manifest().unwrap();
    let options = ResolutionOptions { environment: Some("dev".into()), offline: true, ..Default::default() };
    manager.resolve_dependencies_with_options(&options).unwrap();
    let mut lock = Lockfile::new();
    lock.package.source_hash = Some(cellscript::package::registry::compute_source_hash(path).unwrap());
    lock.merge_resolution(&manager, &manifest, &options).unwrap();
    lock.write_to_root(path).unwrap();
}

fn main() {
    let arg = std::env::args().nth(1);
    if matches!(arg.as_deref(), Some("stream-build" | "stream")) {
        for (profile, index) in [("stream-native", 2), ("stream-extra", 3)] {
            run(profile, "stream", index, arg.as_deref() == Some("stream-build"));
        }
        return;
    }
    let build = arg.as_deref() == Some("build");
    for (profile, source, index) in [("extra", "extra", 5), ("custom", "message", 3), ("mixed", "native", 4)] {
        run(profile, source, index, build);
    }
}

fn run(profile: &str, source: &str, index: usize, build: bool) {
    let native = profile == "mixed";
    let streaming = source == "stream";
    let path = if streaming && !build {
        "research/mixed-bundle/stream/stream.json"
    } else if streaming {
        "docs/stream.json"
    } else if native {
        "docs/mixed.json"
    } else if build {
        "docs/placement.json"
    } else {
        "research/mixed-bundle/readers.json"
    };
    let saved: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let network = json!({"chain_id":"ckb_integration_test","genesis_hash":saved["genesis"]});
    let dir = format!("target/{profile}-review");
    let work = Path::new(&dir);
    let pkg = work.join("receipt");
    freeze(&pkg, &network, source);
    let path = pkg.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let action = if profile == "stream-extra" { "via_extra" } else { "verify" };
    let entry = EntrySelection::Action(action.into());
    let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    let digest = format!("0x{}", hex::encode(Sha256::digest(elf)));
    eprintln!("{profile} {} bytes {digest}", elf.len());
    assert_eq!(module.artifact(), elf);
    let strict = cellscript::proof_plan::soundness::check_metadata(module.metadata(), true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    if build {
        if streaming {
            fs::write(work.join("receipt.elf"), elf).unwrap();
            return;
        }
        if profile == "custom" {
            assert_ne!(hash(elf), saved["code_hashes"][index]);
            assert_eq!(digest, "0x2e41ac5db3e2d580a424f05c06aa61af879febb976f5cb6cefb2def32dff2f2b");
        } else {
            assert_eq!(digest, saved["sha256"][index]);
        }
        fs::write(work.join("receipt.elf"), elf).unwrap();
        return;
    }
    assert_eq!(hash(elf), saved["code_hashes"][index]);
    assert_eq!(digest, saved["sha256"][index]);
    fs::write(work.join("receipt.elf"), elf).unwrap();
    fs::write(work.join("metadata.json"), metadata).unwrap();
    fs::write(work.join("record.json"), record).unwrap();
    fs::write(work.join("map.json"), map).unwrap();
    write(&work.join("ordinary.json"), &serde_json::to_value(module.metadata()).unwrap());
    let ty = if let Some(arm) = profile.strip_prefix("stream-") {
        &saved["stream"][arm]["mint"]["commit"]["tx"]["outputs"][0]["type"]
    } else if native {
        &saved["mixed"]["issued"]["tx"]["outputs"][1]["type"]
    } else {
        &saved[profile]["mint"]["commit"]["tx"]["outputs"][0]["type"]
    };
    let mut descriptors = vec![];
    for (name, file) in [("developer", "ordinary.json"), ("architect", "metadata.json")] {
        let status = Command::new(std::env::var("SDK_CLI").unwrap())
            .current_dir(work)
            .args(["gen-builder", "--metadata", file, "--target", "typescript", "--output", &format!("{name}-sdk")])
            .status()
            .unwrap();
        assert!(status.success());
        let mut item = json!({"id":"receipt","package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
            "entry":{"kind":"action","name":action},"script_role":"type",
            "files":{"artifact":"receipt.elf","metadata":file,"builder_manifest":format!("{name}-sdk/cellscript-builder-manifest.json")},
            "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":ty,
            "code_cell_dep":{"out_point":{"tx_hash":saved["deployment"]["tx_hash"],"index":index},"dep_type":"code"}}});
        if name == "developer" {
            item["compiled_source"] = json!({"package":"receipt","environment":"dev"});
        } else {
            item["files"]["lowering_record"] = json!("record.json");
            item["files"]["source_map"] = json!("map.json");
        }
        descriptors.push(item);
    }
    let mut result = vec![];
    let steps: &[&str] = if native { &["mint", "burn", "reversed"] } else { &["mint", "burn"] };
    for &name in steps {
        result.push(review(work, &saved, &network, &descriptors, name, profile));
    }
    write(&work.join("evidence.json"), &json!(result));
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}

fn review(work: &Path, saved: &Value, network: &Value, items: &[Value], name: &str, profile: &str) -> Value {
    let study = if let Some(arm) = profile.strip_prefix("stream-") { &saved["stream"][arm] } else { &saved[profile] };
    let legacy_first = name == "reversed";
    let (parent, receipt, port, table, ins, outs) = match name {
        _ if profile != "mixed" => {
            let parent = if name == "mint" { &saved["deployment"] } else { &study["mint"]["commit"] };
            (parent, &study[name]["commit"], "owner", (profile == "stream-native").then_some(0), vec!["owner"], vec!["owner"])
        }
        "mint" => (&saved["deployment"], &study["issued"], "standard", Some(1), vec!["legacy"], vec!["change", "standard", "legacy"]),
        "burn" => (&study["issued"], &study["redeemed"], "standard", Some(0), vec!["standard", "legacy"], vec!["standard", "legacy"]),
        "reversed" => {
            (&study["issued"], &study["rejected"][4], "legacy", Some(1), vec!["legacy", "standard"], vec!["standard", "legacy"])
        }
        _ => unreachable!(),
    };
    if legacy_first {
        assert_eq!(receipt["result"]["expected"]["error_code"], 25);
    } else {
        assert_eq!(receipt["status"]["status"], "committed");
    }
    let tx = &receipt["tx"];
    let original: packed::Transaction = serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into();
    let mut inputs = vec![];
    for input in tx["inputs"].as_array().unwrap() {
        let prev = point(&input["previous_output"]);
        assert_eq!(prev["tx_hash"], parent["tx_hash"]);
        let mut v = cell(&parent["tx"], prev["index"].as_u64().unwrap() as usize);
        v["out_point"] = prev;
        v["since"] = json!(number(&input["since"]));
        inputs.push(v);
    }
    let outputs: Vec<_> = (0..original.raw().outputs().len()).map(|i| cell(tx, i)).collect();
    let deps: Vec<_> = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect();
    let ty = &items[0]["deployment"]["script"];
    let (location, head) = if let Some(pos) = inputs.iter().position(|c| c["type"] == *ty) {
        ("input", pos)
    } else {
        ("output", outputs.iter().position(|c| c["type"] == *ty).unwrap())
    };
    if let Some(index) = table {
        assert_eq!(index != head, legacy_first);
    }
    let recipe = json!({"roots":[name],"actions":{(name):{"inputs":ins,"outputs":outs,
        "entry":{"entry":items[0]["entry"],"location":location,"port":port,"script_role":"type","script":ty}}}});
    let plan = serde_json::from_value::<Recipe>(recipe.clone()).unwrap().plan().unwrap();
    let roles = |ports: &Vec<&str>, cells: &Vec<Value>| {
        assert_eq!(ports.len(), cells.len());
        ports.iter().zip(cells).map(|(port, v)| (RecipeRole::new(name, *port), v.clone())).collect()
    };
    let inputs = plan.bind_inputs(roles(&ins, &inputs)).unwrap();
    let outputs = plan.bind_outputs(roles(&outs, &outputs)).unwrap();
    let mut slots = vec![];
    let mut claims = vec![];
    for (index, w) in original.witnesses().into_iter().enumerate() {
        let bytes = w.raw_data();
        if Some(index) == table {
            let parsed = packed::WitnessArgs::from_slice(&bytes).unwrap();
            let mut slot = json!({});
            for (field, part) in [("lock", parsed.lock()), ("input_type", parsed.input_type()), ("output_type", parsed.output_type())]
            {
                if let Some(value) = part.to_opt() {
                    slot[field] = json!(hash(&value.raw_data()));
                    slot[format!("{field}_bytes")] = json!(format!("0x{}", hex::encode(value.raw_data())));
                }
            }
            claims.push(json!({"name":"request","artifact":"receipt","field":"input_type","index":head,
                "ownership":"shared-read","abi":"cellscript-entry-witness-v1","value_commitment":slot["input_type"]}));
            slots.push(slot);
        } else {
            let (schema, domain) = match (profile, index) {
                ("stream-native", 1) => ("bounded-material:8193", "ckb-default-hash"),
                ("stream-extra", 2) => ("bounded-material:8193", "ckb-tcob-sgohash"),
                ("extra" | "stream-extra", 1) => ("CSARGv1:recipient:Hash,operation:u32le", "ckb-tcob-sgohash"),
                ("custom", 0) => ("SighashAll:0xff000001,table(message,seal:Bytes65)", "ckb-tcob-sighash"),
                ("custom", 1) => ("opaque:additional-witness", "ckb-tcob-sighash"),
                ("mixed", 2) => ("CSARGv1:recipient:Hash,operation:u32le", "both-owners-extra"),
                ("mixed", _) | ("extra" | "stream-extra", 0) => ("SighashAllOnly:0xff000002,table(seal:Bytes65)", "ckb-tcob-sgohash"),
                _ => unreachable!(),
            };
            let abi = hash(schema.as_bytes());
            let digest = hash(&bytes);
            slots.push(json!({"raw":{"bytes":tx["witnesses"][index],"schema_hash":abi,"commitment":digest}}));
            claims.push(json!({"name":format!("assemble-{index}"),"artifact":"receipt","field":"raw","index":index,
                "ownership":"exclusive-write","abi":abi,"value_commitment":digest,"signing_domain":domain}));
        }
    }
    let mut data = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
        "transaction":{"version":0,"inputs":inputs,"outputs":outputs,"cell_deps":deps,"header_deps":[],"witnesses":slots,
            "fee_policy_hash":hash(b"no-fee"),"change_policy_hash":hash(b"exact-outputs")},
        "roles":[{"name":"first","artifact":"receipt","location":location,"index":head,"ownership":"shared-read","expected_type":ty}],
        "witnesses":claims});
    for (mode, item) in ["developer", "architect"].into_iter().zip(items) {
        data["artifacts"] = json!([item]);
        write(&work.join(format!("{name}-{mode}.json")), &data);
        if table.is_none() || profile == "stream-native" {
            // A materializer may copy the signed records. It cannot change their commitments.
            assert_eq!(slots.len(), if profile == "stream-extra" { 3 } else { 2 });
            for index in 0..slots.len() {
                if table == Some(index) {
                    continue;
                }
                let mut changed = data.clone();
                let mut altered = decode(&slots[index]["raw"]["bytes"]);
                *altered.last_mut().unwrap() ^= 1;
                changed["transaction"]["witnesses"][index]["raw"]["bytes"] = json!(format!("0x{}", hex::encode(altered)));
                let probe = work.join("changed.json");
                write(&probe, &changed);
                let error = if mode == "developer" {
                    check_compiled_protocol_bundle_file(&probe).err().unwrap()
                } else {
                    check_protocol_bundle_file(&probe).err().unwrap()
                };
                assert!(error.message.contains(&format!("witness[{index}].raw_bytes does not match")), "{error:?}");
            }
        }
    }
    if legacy_first {
        let dev = check_compiled_protocol_bundle_file(&work.join("reversed-developer.json")).err().unwrap();
        let arch = check_protocol_bundle_file(&work.join("reversed-architect.json")).err().unwrap();
        let reason = "witness 0 mixes raw and WitnessArgs claims";
        assert!(dev.message.contains(reason), "{dev:?}");
        assert!(arch.message.contains(reason), "{arch:?}");
        return json!({"step":name,"recipe":recipe,"developer":dev.message,"architect":arch.message,"node_type_exit":25,
            "entry_witness":head,"table_index":table,"signed_bytes_sha256":hex::encode(Sha256::digest(original.as_slice()))});
    }
    let developer = check_compiled_protocol_bundle_file(&work.join(format!("{name}-developer.json"))).unwrap();
    let architect = check_protocol_bundle_file(&work.join(format!("{name}-architect.json"))).unwrap();
    assert_eq!(developer.status, "ok", "{:?}", developer.conflicts);
    assert_eq!(architect.status, "ok", "{:?}", architect.conflicts);
    plan.check_compiled_projection(&developer.bundle).unwrap();
    plan.check_bundle(&architect.bundle).unwrap();
    let dev = serde_json::to_vec(&developer).unwrap();
    let arch = serde_json::to_vec(&architect).unwrap();
    assert!(materialize_protocol_bundle_report(&dev).is_err());
    assert!(materialize_compiled_protocol_bundle_report(&dev, &architect.bundle_hash).is_err());
    let (a, da) = materialize_compiled_protocol_bundle_report(&dev, &developer.bundle_hash).unwrap();
    let (b, db) = materialize_protocol_bundle_report(&arch).unwrap();
    assert_eq!(a.data().as_slice(), original.as_slice());
    assert_eq!(b.data().as_slice(), original.as_slice());
    assert_eq!(da.fee_shannons, 0);
    assert_eq!(db.fee_shannons, 0);
    assert_eq!(da.raw_transaction_hash, receipt["tx_hash"]);
    assert_eq!(db.raw_transaction_hash, receipt["tx_hash"]);
    if table.is_none() || profile == "stream-native" {
        return json!({"profile":profile,"step":name,"transaction":receipt["tx_hash"],"bytes":original.as_slice().len(),
            "sha256":hex::encode(Sha256::digest(original.as_slice())),"recipe":recipe,"developer":da.artifact_assurance,
            "architect":db.artifact_assurance,"type_head":head,"slot_sizes":original.witnesses().into_iter().map(|s|s.raw_data().len()).collect::<Vec<_>>(),
            "entry_witness":table, "compiler_artifacts":1,"stale_commitment_rejections_per_mode":slots.len()-usize::from(table.is_some())});
    }
    json!({"step":name,"transaction":receipt["tx_hash"],"bytes":original.as_slice().len(),
        "sha256":hex::encode(Sha256::digest(original.as_slice())),"recipe":recipe,"developer":da.artifact_assurance,
        "architect":db.artifact_assurance,"entry_witness":head,"compiler_artifacts":1})
}
