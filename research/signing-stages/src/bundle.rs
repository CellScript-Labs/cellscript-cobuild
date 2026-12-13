// SPDX-License-Identifier: MIT
use super::*;
use cellscript::{
    EntryWitnessArg,
    package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::*;

pub struct Build {
    pub elf: Vec<u8>,
    pub interface: [u8; 32],
    pub metadata: cellscript::CompileMetadata,
    package: &'static str,
    identity: Value,
    dir: PathBuf,
}

fn network() -> Value {
    json!({"chain_id":CHAIN,"genesis_hash":GENESIS})
}
fn number(v: &Value) -> Result<u64> {
    Ok(u64::from_str_radix(v.as_str().context("hex number")?.strip_prefix("0x").context("prefix")?, 16)?)
}
fn point(v: &Value) -> Result<Value> {
    Ok(json!({"index":number(&v["index"])?,"tx_hash":v["tx_hash"]}))
}
fn cell(tx: &Value, i: usize) -> Result<Value> {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone())?.into();
    Ok(json!({"cell_commitment":ckb_hash_hex(&[packed.as_slice(),&decode_hex(data.as_str().context("data")?)?].concat()),
    "capacity":number(&out["capacity"])?,"lock":out["lock"],"type":out["type"],"data":data}))
}
impl Build {
    pub fn compile(dir: PathBuf, package: &'static str) -> Result<Self> {
        let path = dir.join(package);
        fs::create_dir_all(path.join("src"))?;
        for file in ["src/main.cell", "Cell.toml", "Cell.lock"] {
            fs::copy(Path::new(LAB).join(package).join(file), path.join(file))?;
        }
        let root = camino::Utf8Path::from_path(&path).context("path")?;
        let entry = EntrySelection::Action("verify".into());
        let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone())?;
        let independent = compile_module(root, "dev", Default::default(), entry)?;
        let [elf, metadata, record, map] = independent.bundle();
        ensure!(module.artifact() == elf);
        let strict = cellscript::proof_plan::soundness::check_metadata(module.metadata(), true);
        ensure!(strict.issue_count == 0, "{:?}", strict.issues);
        ensure!(module.metadata().runtime.signing_transcripts.len() == 1);
        for (file, bytes) in [("receipt.elf", elf), ("metadata.json", metadata), ("record.json", record), ("map.json", map)] {
            fs::write(dir.join(file), bytes)?;
        }
        let ordinary = serde_json::to_value(module.metadata())?;
        ensure!(ordinary["actions"][0]["effects"]["process_ops"] == json!(["spawn", "wait"]));
        fs::write(dir.join("ordinary.json"), serde_json::to_vec_pretty(&ordinary)?)?;
        for (name, file) in MODES {
            ensure!(
                Command::new(std::env::var("SDK_CLI")?)
                    .current_dir(&dir)
                    .args(["gen-builder", "--metadata", file, "--target", "typescript", "--output", &format!("{name}-sdk")])
                    .status()?
                    .success()
            );
        }
        let identity = json!({"id":"receipt","package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
            "entry":{"kind":"action","name":"verify"},"script_role":"type"});
        let interface = hex::decode(ordinary["interface_hash"].as_str().context("interface")?)?.try_into().expect("digest");
        Ok(Self { package, elf: elf.to_vec(), interface, metadata: module.metadata().clone(), identity, dir })
    }
    pub fn entry(&self, ty: &Value, mint: bool) -> Result<Vec<u8>> {
        Ok(self.metadata.actions[0].entry_witness_args(&[
            EntryWitnessArg::Hash(script(ty)?.calc_script_hash().as_slice().try_into()?),
            EntryWitnessArg::U32(if mint { 1 } else { 2 }),
        ])?)
    }
    pub fn prepare(
        &self,
        ctx: &Vm,
        parent: &Value,
        tx: &TransactionView,
        ty: &Value,
        mint: bool,
    ) -> Result<Vec<(Preparation, ProtocolBundleMaterializationEvidence)>> {
        let rpc = rpc(tx)?;
        let mut inputs = vec![];
        let mut live = vec![];
        for (i, prev) in tx.inputs().into_iter().enumerate() {
            let p = point(&rpc["inputs"][i]["previous_output"])?;
            ensure!(p["tx_hash"] == parent["tx_hash"]);
            let mut v = cell(&parent["tx"], p["index"].as_u64().context("index")? as usize)?;
            v["out_point"] = p;
            v["since"] = json!(0);
            inputs.push(v);
            live.push(ctx.get_cell(&prev.previous_output()).context("parent")?);
        }
        let outputs = (0..tx.outputs().len()).map(|i| cell(&rpc, i)).collect::<Result<Vec<_>>>()?;
        let deps = rpc["cell_deps"]
            .as_array()
            .context("deps")?
            .iter()
            .map(|d| Ok(json!({"out_point":point(&d["out_point"])?,"dep_type":"code"})))
            .collect::<Result<Vec<_>>>()?;
        let (name, location, ins, outs) = if self.package == "cpc" {
            if mint {
                ("initialize", "output", vec!["funding"], vec!["policy"])
            } else {
                ("rotate", "input", vec!["policy"], vec!["successor"])
            }
        } else if mint {
            ("mint", "output", vec!["owner", "peer"], vec!["receipt", "refund"])
        } else {
            ("burn", "input", vec!["receipt"], vec!["owner"])
        };
        let recipe = json!({"roots":[name],"actions":{(name):{"inputs":ins,"outputs":outs,
           "entry":{"entry":self.identity["entry"],"location":location,"port":if self.package=="cpc" {"policy"} else {"receipt"},"script_role":"type","script":ty}}}});
        let plan = serde_json::from_value::<Recipe>(recipe)?.plan()?;
        let roles =
            |ports: Vec<&str>, cells: Vec<Value>| ports.into_iter().zip(cells).map(|(p, c)| (RecipeRole::new(name, p), c)).collect();
        let inputs = plan.bind_inputs(roles(ins, inputs))?;
        let outputs = plan.bind_outputs(roles(outs, outputs))?;
        let mut slots = vec![];
        for w in tx.witnesses().into_iter() {
            let args = packed::WitnessArgs::from_slice(&w.raw_data())?;
            let mut slot = json!({});
            for (field, part) in [("lock", args.lock()), ("input_type", args.input_type())] {
                if let Some(bytes) = part.to_opt() {
                    slot[field] = json!(ckb_hash_hex(&bytes.raw_data()));
                    slot[format!("{field}_bytes")] = json!(hex0x(&bytes.raw_data()));
                }
            }
            slots.push(slot);
        }
        let mut data = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network(),
            "transaction":{"version":0,"inputs":inputs,"outputs":outputs,"cell_deps":deps,"header_deps":[],"witnesses":slots,
              "fee_policy_hash":ckb_hash_hex(b"no-fee"),"change_policy_hash":ckb_hash_hex(b"exact-outputs")},
            "roles":[{"name":"first","artifact":"receipt","location":location,"index":0,"ownership":"shared-read","expected_type":ty}],
            "witnesses":[{"name":"request","artifact":"receipt","field":"input_type","index":0,
                "ownership":"shared-read","abi":"cellscript-entry-witness-v1","value_commitment":slots[0]["input_type"]}]});
        for (mode, file) in MODES {
            let mut item = self.identity.clone();
            item["files"] = json!({"artifact":"receipt.elf","metadata":file,"builder_manifest":format!("{mode}-sdk/cellscript-builder-manifest.json")});
            item["deployment"] =
                json!({"network":network(),"artifact_hash":hex::encode(ckb_hash(&self.elf)),"script":ty,"code_cell_dep":deps[3]});
            if mode == "developer" {
                item["compiled_source"] = json!({"package":self.package,"environment":"dev"});
            } else {
                item["files"]["lowering_record"] = json!("record.json");
                item["files"]["source_map"] = json!("map.json");
            }
            data["artifacts"] = json!([item]);
            fs::write(self.dir.join(format!("{name}-{mode}.json")), serde_json::to_vec_pretty(&data)?)?;
        }
        let dev = check_compiled_protocol_bundle_file(&self.dir.join(format!("{name}-developer.json")))?;
        let arch = check_protocol_bundle_file(&self.dir.join(format!("{name}-architect.json")))?;
        ensure!(dev.status == "ok", "{:?}", dev.conflicts);
        ensure!(arch.status == "ok", "{:?}", arch.conflicts);
        plan.check_compiled_projection(&dev.bundle)?;
        plan.check_bundle(&arch.bundle)?;
        let mut preparations = vec![];
        for (prepared, ev) in [
            materialize_compiled_protocol_bundle_report(&serde_json::to_vec(&dev)?, &dev.bundle_hash)?,
            materialize_protocol_bundle_report(&serde_json::to_vec(&arch)?)?,
        ] {
            ensure!(prepared.data().as_slice() == tx.data().as_slice() && ev.fee_shannons == 0);
            let resolved = protocol_bundle_live_resolution_evidence(tx, &ev, CHAIN, GENESIS, &live)?;
            let out_point = tx.cell_deps().get(3).context("type dep")?.out_point();
            let (output, data) = ctx.get_cell(&out_point).context("code")?;
            ensure!(data.as_ref() == self.elf);
            let observed = ProtocolBundleCellDepObservation {
                transaction_cell_dep_index: 3,
                root: ProtocolBundleLiveCellObservation { out_point, output, data },
                dep_group_members: vec![],
            };
            let deps = protocol_bundle_dependency_resolution_evidence(tx, &ev, &resolved, &[observed])?;
            preparations.push((protocol_bundle_ready_to_sign_evidence(tx, &ev, &resolved, &deps)?, ev));
        }
        Ok(preparations)
    }
}
const MODES: [(&str, &str); 2] = [("developer", "ordinary.json"), ("architect", "metadata.json")];
