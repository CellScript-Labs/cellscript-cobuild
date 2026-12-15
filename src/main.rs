use camino::Utf8Path;
use cellscript::CompileOptions;
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};
use sha2::{Digest, Sha256};
use std::fs;

fn main() {
    for name in ["native", "extra", "message", "main", "stream", "stream-extra", "ordinary", "segment"] {
        let (source, entry) = if name == "stream-extra" { ("stream", "via_extra") } else { (name, "verify") };
        let src = format!("src/{source}.cell");
        let file = Utf8Path::new("target/artifacts").join(format!("{name}.elf"));
        let opts =
            CompileOptions { target: Some("riscv64-elf".into()), target_profile: Some("ckb".into()), ..Default::default() };
        let lock = matches!(name, "ordinary" | "segment");
        let program = if lock {
            cellscript::compile_path_with_executable_surface_policy(
                "locks",
                opts,
                Some(cellscript::CompileEntryScope::Lock(name.to_owned())),
                cellscript::ExecutableSurfacePolicy::DenyFailClosed,
            )
        } else {
            cellscript::compile_file_with_entry_action(src.as_str(), opts, entry)
        }
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        program.validate().unwrap();
        program.write_to_path(&file).unwrap();
        let meta = program.default_metadata_path(&file);
        program.write_metadata_to_path(&meta).unwrap();
        let (record, map) = program.write_verified_artifact_sidecars(&file).unwrap().unwrap();
        let report = check_bundle(
            &fs::read(&file).unwrap(),
            &fs::read(meta).unwrap(),
            &fs::read(record).unwrap(),
            &fs::read(map).unwrap(),
            &CheckerBudgets::default(),
        )
        .unwrap();
        assert!(!report.semantic_equivalence_claimed);
        let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
        println!(
            "{name}   bytes={}   sha256={}   proof_records={}   strict_issues={}",
            program.artifact_bytes.len(),
            hex::encode(Sha256::digest(&program.artifact_bytes)),
            program.metadata.runtime.proof_plan.len(),
            strict.issue_count
        );
        assert_eq!(strict.issue_count, 0, "{src}: {:?}", strict.issues);
        if lock {
            continue;
        }
        let metadata = serde_json::to_value(&program.metadata).unwrap();
        let action = metadata["actions"].as_array().unwrap().iter().find(|a| a["name"] == entry).unwrap();
        let reads = action["effects"]["context_reads"].as_array().unwrap();
        let mut expected = vec![
            ("group-input", "cardinality"),
            ("group-input", "cell-data"),
            ("group-output", "cardinality"),
            ("group-output", "cell-data"),
        ];
        if name != "main" {
            expected.push(("current-script", "script"));
        }
        if matches!(name, "extra" | "stream" | "stream-extra") {
            expected.push(("input", "cardinality"));
        }
        if name != "native" {
            expected.push(("input", "witness"));
        }
        assert_eq!(reads.len(), expected.len(), "{src}");
        for (source, access) in expected {
            assert!(reads.iter().any(|r| r["source"]["kind"] == source && r["access"] == access), "{src} {source} {access}");
        }
        // Entry decoding is a wrapper contract, independent of body effects.
        let params = action["params"].as_array().unwrap();
        assert_eq!(params.len(), if matches!(name, "native" | "stream") { 2 } else { 0 });
        assert!(params.iter().all(|arg| arg["source"] == "witness"));
    }
}
