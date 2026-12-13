// SPDX-License-Identifier: MIT
//! Replay host-resolved preimages in a neutral transaction. This test does
//! not replace any original Lock or resolve outpoints inside the guest.
use cellscript::{CompileOptions, EntryWitnessArg, ExecutableSurfacePolicy};
use cellscript_artifact_checker::transcript::{PackedTranscript, Span};
use ckb_testtool::ckb_types::{bytes::Bytes, packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf, process::Command};

#[path = "support/ckb_script_runner.rs"]
#[allow(dead_code)]
mod runner;

#[path = "support/cost_measurement.rs"]
#[allow(dead_code)]
mod cost_measurement;
#[path = "support/cost_trace.rs"]
mod cost_trace;

fn observe(
    ctx: &ckb_testtool::context::Context,
    tx: &ckb_testtool::ckb_types::core::TransactionView,
    script: &packed::Script,
) -> Value {
    let trace = cost_trace::measure(ctx, tx, script, ckb_testtool::ckb_script::ScriptGroupType::Type, 10_000_000);
    assert_eq!(trace.status, "measured", "{:?}", trace.unavailable_reason);
    assert_eq!(trace.exit_code, Some(0));
    assert_eq!(trace.vms.len(), 1);
    let image = &trace.vms[0];
    let cycles = trace.authoritative_cycles.unwrap();
    let instructions = image.instructions.values().sum::<u64>();
    let compute = image.pcs.values().map(|pc| pc.instruction_cycles).sum::<u64>();
    let synchronous = image.pcs.values().map(|pc| pc.synchronous_syscall_cycles).sum::<u64>();
    let scheduler = trace.scheduler_and_loading_cycles.unwrap();
    assert_eq!(cycles, compute + synchronous + scheduler);
    json!({"cycles":cycles,"instruction_cycles":compute,"syscall_cycles":synchronous,"scheduler_cycles":scheduler,
        "instructions":instructions,"stack":image.observed_stack_bytes,"pages_bytes":image.touched_guest_page_bytes,
        "syscalls":image.syscalls,"sha256":image.program_sha256})
}

#[test]
fn replay() {
    let work = PathBuf::from(std::env::var_os("GTP_TRANSCRIPT_OUTPUT").unwrap());
    let load = |name: &str| serde_json::from_slice::<Value>(&fs::read(work.join(name)).unwrap()).unwrap();
    let inputs = load("inputs.json");
    let mut groups = BTreeMap::<String, Vec<Value>>::new();
    let mut add = |v: Value| groups.entry(v["personalization"].as_str().unwrap().to_string()).or_default().push(v);
    assert_eq!(inputs.as_array().unwrap().len(), 98);
    for row in inputs.as_array().unwrap() {
        add(row.clone());
    }
    let controls = load("signing-vectors.json");
    for group in controls["vectors"].as_array().unwrap() {
        for (i, data) in controls["payloads"].as_array().unwrap().iter().enumerate() {
            add(json!({"personalization":group["parameter"],"digest":group["digests"][i],"preimage":data,"control":true}));
        }
    }
    assert_eq!(groups.len(), 12);
    let review = std::env::var_os("GTP_REVIEW").is_some();
    let mut report = vec![];
    let mut sdk_cases = vec![];
    for (personalization, rows) in groups {
        let domain = hex::decode(&personalization).unwrap();
        let name = String::from_utf8(domain.clone()).unwrap();
        let source = format!(
            r#"
module replay;
action verify(witness start: u64, witness size: u64, witness expected: Hash) -> u64 {{
    let offsets: Vec<u64> = [start];
    let sizes: Vec<u64> = [size];
    let prefix: Vec<u8> = [];
    let suffix: Vec<u8> = [];
    let domain: Vec<u8> = {domain:?};
    require ckb::transaction_blake2b_personalized(offsets, sizes, prefix, suffix, domain) == expected;
    return 0;
}}"#
        );
        let result = cellscript::compile_with_executable_surface_policy(
            &source,
            CompileOptions { target: Some("riscv64-elf".into()), target_profile: Some("ckb".into()), ..Default::default() },
            ExecutableSurfacePolicy::DenyFailClosed,
        )
        .unwrap();
        result.validate().unwrap();
        cellscript::proof_plan::soundness::validate_metadata(&result.metadata, true).unwrap();
        assert_eq!(result.metadata.runtime.signing_transcripts.len(), 1);
        let baseline = (domain == b"ckb-default-hash").then(|| {
            let fixed = source.lines().filter(|l| !l.contains("let domain:")).collect::<Vec<_>>().join("\n").replace(
                "transaction_blake2b_personalized(offsets, sizes, prefix, suffix, domain)",
                "transaction_blake2b_gather(offsets, sizes, prefix, suffix)",
            );
            let compiled = cellscript::compile_with_executable_surface_policy(
                &fixed,
                CompileOptions { target: Some("riscv64-elf".into()), target_profile: Some("ckb".into()), ..Default::default() },
                ExecutableSurfacePolicy::DenyFailClosed,
            )
            .unwrap();
            compiled.validate().unwrap();
            cellscript::proof_plan::soundness::validate_metadata(&compiled.metadata, true).unwrap();
            if std::env::var_os("GTP_OPTIMIZED").is_some() {
                assert_eq!(compiled.metadata.runtime.signing_transcripts, result.metadata.runtime.signing_transcripts);
                assert!(compiled.artifact_bytes == result.artifact_bytes, "default gather and optimized ELF differ");
            } else {
                assert!(compiled.metadata.runtime.signing_transcripts.is_empty());
            }
            compiled.artifact_bytes
        });
        let sdk = tempfile::tempdir_in(&work).unwrap();
        let path = sdk.path().join("main.cell");
        fs::write(&path, &source).unwrap();
        let package = sdk.path().join("sdk");
        let status = Command::new(env!("CARGO_BIN_EXE_cellc"))
            .current_dir(sdk.path())
            .args(["gen-builder", "--target", "typescript", "--target-profile", "ckb"])
            .arg(path)
            .arg("--output")
            .arg(&package)
            .status()
            .unwrap();
        assert!(status.success());
        for row in rows {
            let data = hex::decode(row["preimage"].as_str().unwrap()).unwrap();
            let expected: [u8; 32] = hex::decode(row["digest"].as_str().unwrap()).unwrap().try_into().unwrap();
            let size = data.len();
            let witness = |start: u64, hash| {
                let payload = result.metadata.actions[0]
                    .entry_witness_args(&[EntryWitnessArg::U64(start), EntryWitnessArg::U64(size as u64), EntryWitnessArg::Hash(hash)])
                    .unwrap();
                packed::WitnessArgs::new_builder().input_type(Some(Bytes::from(payload)).pack()).build().as_bytes()
            };
            let mut fixture = runner::build_simple_fixture(Bytes::new(), 1, 1);
            fixture.witnesses = vec![witness(0, expected), Bytes::copy_from_slice(&data)];
            let mut receipt = json!({"domain":name.trim_end_matches(char::from(0)), "domain_bytes":domain.len(),"digest":row["digest"],"bytes":size,"control":row["control"]==true,"elf":result.artifact_bytes.len()});
            receipt["source_sha256"] = hex::encode(Sha256::digest(source.as_bytes())).into();
            receipt["elf_sha256"] = hex::encode(Sha256::digest(&result.artifact_bytes)).into();
            for changed in [false, true] {
                let (execution, measurement) = runner::execute_cellscript_script_with_observer(
                    &result.artifact_bytes,
                    &fixture,
                    |tx, _| {
                        let start = tx.data().as_slice().len() - size;
                        let mut hash = expected;
                        if changed {
                            hash[0] ^= 1;
                        }
                        let mut witnesses: Vec<_> = tx.witnesses().into_iter().collect();
                        witnesses[0] = witness(start as u64, hash).pack();
                        let candidate = tx.as_advanced_builder().set_witnesses(witnesses).build();
                        if !changed {
                            let plan = PackedTranscript {
                                personalization: domain.clone(),
                                prefix: vec![],
                                suffix: vec![],
                                spans: vec![Span { offset: start as u32, length: size as u32 }],
                            };
                            let packed = candidate.data();
                            assert_eq!(plan.chunks(packed.as_slice()).unwrap().concat(), data);
                            assert_eq!(plan.digest(packed.as_slice()).unwrap(), expected);
                            if domain.len() < 16 {
                                let mut padded = plan.clone();
                                padded.personalization.resize(16, 0);
                                assert_ne!(padded.descriptor_hash().unwrap(), plan.descriptor_hash().unwrap());
                                assert_eq!(padded.digest(packed.as_slice()).unwrap(), expected);
                            }
                            receipt["descriptor"] = plan.descriptor_hash().unwrap().into();
                            sdk_cases.push(json!({"bytes":hex::encode(packed.as_slice()),"input":plan,"expected":row["digest"],"descriptor":receipt["descriptor"]}));
                        }
                        candidate
                    },
                    |ctx, tx, script| (review && !changed).then(|| observe(ctx, tx, script)),
                );
                if let Some(m) = measurement {
                    assert_eq!(m["sha256"], receipt["elf_sha256"]);
                    receipt["personalized"] = m;
                }
                assert_eq!(execution.exit_code, if changed { 5 } else { 0 }, "{receipt}: {execution:?}");
                if let Some(elf) = &baseline {
                    let (reference, fixed) = runner::execute_cellscript_script_with_observer(
                        elf,
                        &fixture,
                        |tx, _| {
                            let start = tx.data().as_slice().len() - size;
                            let mut hash = expected;
                            if changed {
                                hash[0] ^= 1;
                            }
                            let mut witnesses: Vec<_> = tx.witnesses().into_iter().collect();
                            witnesses[0] = witness(start as u64, hash).pack();
                            tx.as_advanced_builder().set_witnesses(witnesses).build()
                        },
                        |ctx, tx, script| (review && !changed).then(|| observe(ctx, tx, script)),
                    );
                    if let Some(m) = fixed {
                        assert_eq!(m["sha256"], hex::encode(Sha256::digest(elf)));
                        receipt["ordinary"] = m;
                        assert_eq!(receipt["ordinary"]["syscalls"], receipt["personalized"]["syscalls"]);
                    }
                    assert_eq!(execution.exit_code, reference.exit_code);
                    if !changed {
                        receipt["ordinary_elf"] = elf.len().into();
                        receipt["ordinary_fixture_cycles"] = reference.cycles.into();
                    }
                }
                if !changed {
                    receipt["fixture_cycles"] = execution.cycles.into();
                }
            }
            report.push(receipt);
        }
        fs::write(package.join("cases.json"), serde_json::to_vec(&sdk_cases).unwrap()).unwrap();
        fs::copy(work.join("replay.mjs"), package.join("replay.mjs")).unwrap();
        assert!(
            Command::new("node").arg("--experimental-strip-types").arg("replay.mjs").current_dir(&package).status().unwrap().success()
        );
        sdk_cases.clear();
    }
    assert_eq!(report.len(), 152);
    fs::write(work.join("measurements.json"), serde_json::to_string_pretty(&report).unwrap() + "\n").unwrap();
}
