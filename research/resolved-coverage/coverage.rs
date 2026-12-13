// SPDX-License-Identifier: MIT
//! Compare exact signed transaction messages. This module never selects an
//! external layout by probing witness decoders.
use super::*;
use cellscript_artifact_checker::{code_origin::SuppliedInputCell, transcript::resolved};
use cellscript_ckb_adapter::{
    ProtocolBundleLiveCellObservation as Cell, ProtocolBundleMaterializationEvidence as Evidence,
    signing::coverage::{self, Frame, Profile},
};
use ckb_types::bytes::Bytes;

pub fn compare(work: &Path, step: &str, tx: &packed::Transaction, parent: &Value, receipts: Option<(&Evidence, &Evidence)>) {
    let cells: Vec<_> = tx
        .raw()
        .inputs()
        .into_iter()
        .map(|input| {
            let point = input.previous_output();
            assert_eq!(format!("0x{}", hex::encode(point.tx_hash().as_slice())), parent["tx_hash"]);
            let i: u32 = point.index().unpack();
            let output: ckb_jsonrpc_types::CellOutput = serde_json::from_value(parent["tx"]["outputs"][i as usize].clone()).unwrap();
            let data = Bytes::from(decode(&parent["tx"]["outputs_data"][i as usize]));
            Cell { out_point: point, output: output.into(), data }
        })
        .collect();
    let mut supplied: Vec<_> = cells
        .iter()
        .map(|cell| SuppliedInputCell {
            out_point: cell.out_point.as_slice().try_into().unwrap(),
            output: cell.output.as_slice(),
            data: &cell.data,
        })
        .collect();
    let groups: Value = serde_json::from_slice(&fs::read("docs/mixed-groups.json").unwrap()).unwrap();
    let mut results = vec![];
    let mut bindings = vec![];
    assert_eq!(receipts.is_some(), step != "reversed");
    if step != "mint" {
        let head = tx.witnesses().get(usize::from(step == "reversed")).unwrap();
        let args = packed::WitnessArgs::from_slice(&head.raw_data()).unwrap();
        // Application check. Neither the Type nor the coverage API enforces this condition.
        assert_eq!(args.input_type().to_opt().unwrap().raw_data(), tx.witnesses().get(2).unwrap().raw_data());
    }
    for (i, cell) in cells.iter().enumerate() {
        let standard = (step == "burn" && i == 0) || (step == "reversed" && i == 1);
        let (owner, profile) = if standard {
            ("standard", Profile::SecpSighash {})
        } else {
            ("legacy", Profile::ResolvedInputs { personalization: *b"ckb-tcob-sgohash", message: None })
        };
        let lock = cellscript::ckb_blake2b256(cell.output.lock().as_slice());
        let check = |tx: &packed::Transaction| resolved::review(tx.as_slice(), &supplied, lock, profile).unwrap();
        let trace = check(tx);
        let expected = &groups["signing_digests"][step];
        assert_eq!(format!("0x{}", hex::encode(trace.digest)), *(if step == "mint" { expected } else { &expected[owner] }));
        assert_eq!(trace.coverage.group_inputs, [i]);
        let last = trace.coverage.updates.last().unwrap();
        assert_eq!(last.frame, if standard { Frame::U64Le } else { Frame::U32Le });
        assert_eq!(last.bytes, if step == "mint" { 64 } else { 44 });
        let flip = |slot: usize| {
            let mut ws = tx.witnesses().into_iter().collect::<Vec<_>>();
            let mut value = ws[slot].raw_data().to_vec();
            *value.last_mut().unwrap() ^= 1;
            ws[slot] = Bytes::from(value).pack();
            tx.clone().as_builder().witnesses(ws.pack()).build()
        };
        let changed = flip(cells.len());
        assert_ne!(trace.digest, check(&changed).digest);
        if step != "mint" {
            let table = flip(usize::from(step == "reversed"));
            assert_eq!(trace.digest != check(&table).digest, standard);
            let seal = check(&flip(usize::from(step == "burn")));
            assert_eq!(trace.digest, seal.digest);
            assert_ne!(trace.packed_hash, seal.packed_hash);
        }
        let mut local = json!({"owner":owner});
        let result = json!({"owner":owner, "trace":trace, "digest":hex::encode(trace.digest)});
        if let Some((dev, arch)) = receipts {
            let view = tx.clone().into_view();
            let changed = changed.into_view();
            for (mode, materialization) in [("developer", dev), ("architect", arch)] {
                let reviewed = coverage::review(&view, materialization, &cells, lock, profile).unwrap();
                assert_eq!(reviewed.message, trace);
                // This binding is local to a build because metadata includes
                // the source path. Reproduce it independently for every run.
                let mut bytes = b"cellscript-bundle-lock-review-v1\0".to_vec();
                bytes.extend(
                    serde_json::to_vec(&(
                        &materialization.bundle_hash,
                        materialization.artifact_assurance,
                        &materialization.network_chain_id,
                        &materialization.network_genesis_hash,
                        &trace.packed_hash,
                        &trace.descriptor,
                        trace.digest,
                    ))
                    .unwrap(),
                );
                assert_eq!(reviewed.binding, hex::encode(cellscript::ckb_blake2b256(&bytes)));
                local[mode] = json!({"bundle":materialization.bundle_hash,"binding":reviewed.binding,
                    "assurance":materialization.artifact_assurance, "chain":materialization.network_chain_id,
                    "genesis":materialization.network_genesis_hash});
                assert!(coverage::review(&changed, materialization, &cells, lock, profile).is_err());
                let mut wrong = cells.clone();
                wrong[0].data = Bytes::from_static(b"wrong parent");
                assert!(coverage::review(&view, materialization, &wrong, lock, profile).is_err());
            }
            assert_ne!(local["developer"]["binding"], local["architect"]["binding"]);
            bindings.push(local);
        }
        results.push(result);
    }
    if cells.len() == 2 {
        supplied.swap(0, 1);
        let lock = cellscript::ckb_blake2b256(cells[0].output.lock().as_slice());
        assert!(resolved::review(tx.as_slice(), &supplied, lock, Profile::SecpSighash {}).is_err());
    }
    if !bindings.is_empty() {
        write(&work.join(format!("{step}-bindings.json")), &json!(bindings));
    }
    write(&work.join(format!("{step}-coverage.json")), &json!(results));
}
