#[allow(dead_code)]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;

use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn observe(
    context: &Context,
    tx: &TransactionView,
    script: &packed::Script,
    role: ScriptGroupType,
    elf: &[u8],
    expected: bool,
) -> Value {
    let max = 100_000_000;
    let verdict = context.verify_tx(tx, max);
    let observed = cost_trace::measure(context, tx, script, role, max);
    assert_eq!(observed.status, "measured", "{:?}", observed.unavailable_reason);
    assert_eq!(verdict.is_ok(), expected, "whole transaction: {verdict:?}");
    assert_eq!(observed.exit_code == Some(0), expected, "group: {:?}", observed.exit_code);
    let [vm] = observed.vms.as_slice() else { panic!("expected exactly one VM") };
    assert_eq!(vm.program_sha256, hex::encode(Sha256::digest(elf)));
    assert!(observed.authoritative_cycles.unwrap() > 0);
    let lock = packed::Script::new_builder().args(Bytes::from(vec![0; 20]).pack()).build();
    let code = packed::CellOutput::new_builder().lock(lock).build();
    let occupied = code.occupied_capacity(ckb_testtool::ckb_types::core::Capacity::bytes(elf.len()).unwrap()).unwrap();
    assert_eq!(occupied.as_u64(), (elf.len() as u64 + 61) * 100_000_000);
    json!({
        "code_cell_shannons": occupied.as_u64(),
        "elf_sha256": vm.program_sha256, "elf_bytes": elf.len(),
        "exit": observed.exit_code, "group_cycles": observed.authoritative_cycles,
        "stack_bytes": vm.observed_stack_bytes, "touched_bytes": vm.touched_guest_page_bytes,
        "tx_bytes": tx.data().as_slice().len(), "script_hash": hex::encode(script.calc_script_hash().as_slice()),
    })
}

fn save(rows: Vec<Value>) {
    let summary = serde_json::to_string_pretty(&rows).unwrap() + "\n";
    std::fs::create_dir_all("target").unwrap();
    std::fs::write("target/measurements.json", &summary).unwrap();
    {
        let reference = std::fs::read_to_string("docs/measurements.json").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&reference).unwrap(), json!(rows));
    }
}
// One synthetic transaction per case. Only the selected Type group is measured.
// Test locks and unrelated Type groups use ckb-testtool's always-success binary.
struct Case {
    name: &'static str,
    accept: bool,
    inputs: usize,
    outputs: usize,
    before: Vec<u8>,
    after: Vec<u8>,
    input_capacity: u64,
    output_capacity: u64,
    witness: Vec<u8>,
    lock_args: Vec<u8>,
    different_lock: bool,
}

fn case(name: &'static str, accept: bool) -> Case {
    Case {
        name,
        accept,
        inputs: 1,
        outputs: 1,
        before: vec![],
        after: vec![],
        input_capacity: 30_000_000_000,
        output_capacity: 30_000_000_000,
        witness: vec![],
        lock_args: vec![],
        different_lock: false,
    }
}

fn fixture(elf: &[u8], c: Case) -> Value {
    eprintln!("{}", c.name);
    let mut ctx = Context::new_with_deterministic_rng();
    let helper = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let code = ctx.deploy_cell(Bytes::copy_from_slice(elf));
    let input_lock = ctx.build_script(&helper, c.lock_args.clone().into()).unwrap();
    let output_lock =
        if c.different_lock { ctx.build_script(&helper, Bytes::from_static(b"other")).unwrap() } else { input_lock.clone() };
    let ty = ctx.build_script(&code, Bytes::new()).unwrap();
    let mut builder = TransactionBuilder::default();
    for i in 0..c.inputs.max(1) {
        let cell = packed::CellOutput::new_builder()
            .lock(input_lock.clone())
            .type_((i < c.inputs).then(|| ty.clone()).pack())
            .capacity(c.input_capacity)
            .build();
        let previous = ctx.create_cell(cell, c.before.clone().into());
        builder = builder.input(packed::CellInput::new_builder().previous_output(previous).build());
    }
    for i in 0..c.outputs.max(1) {
        let output = packed::CellOutput::new_builder()
            .lock(output_lock.clone())
            .type_((i < c.outputs).then(|| ty.clone()).pack())
            .capacity(c.output_capacity)
            .build();
        builder = builder.output(output).output_data(Bytes::copy_from_slice(&c.after).pack());
    }
    let tx = ctx.complete_tx(builder.witness(Bytes::copy_from_slice(&c.witness).pack()).build());
    let observation = observe(&ctx, &tx, &ty, ScriptGroupType::Type, elf, c.accept);
    json!({"case":c.name, "accept":c.accept, "input_count":c.inputs, "output_count":c.outputs,
        "input_capacity":c.input_capacity, "output_capacity":c.output_capacity,
        "input_data_sha256":hex::encode(Sha256::digest(&c.before)), "output_data_sha256":hex::encode(Sha256::digest(&c.after)),
        "input_lock_args":hex::encode(&c.lock_args), "different_output_lock":c.different_lock,
        "witness_sha256":hex::encode(Sha256::digest(&c.witness)), "cellscript":observation})
}

#[test]
fn selected_predicate_in_ckb_vm() {
    let program = cellscript::compile_file_with_entry_action(
        "src/main.cell",
        cellscript::CompileOptions { target: Some("riscv64-elf".into()), target_profile: Some("ckb".into()), ..Default::default() },
        "verify",
    )
    .unwrap();
    program.validate().unwrap();
    let elf = cellscript::strip_vm_abi_trailer(&program.artifact_bytes);
    let cases = scenarios();
    assert!(cases.iter().any(|c| c.accept) && cases.iter().any(|c| !c.accept));
    let names: std::collections::BTreeSet<_> = cases.iter().map(|c| c.name).collect();
    assert_eq!(names.len(), cases.len());
    save(cases.into_iter().map(|c| fixture(elf, c)).collect());
}
fn scenarios() -> Vec<Case> {
    [
        ("mint", "MINT", 0, 1, 1, true),
        ("burn", "BURN", 1, 0, 1, true),
        ("mint multiple outputs", "MINT", 0, 2, 1, true),
        ("empty first output", "MINT", 0, 1, 0, false),
        ("empty first input", "BURN", 1, 0, 0, false),
        ("mint with input", "MINT", 1, 1, 1, false),
        ("burn with output", "BURN", 1, 1, 1, false),
        ("unknown", "SEND", 0, 1, 1, false),
        ("trailing data", "BURN!", 1, 0, 1, false),
    ]
    .into_iter()
    .map(|(name, tag, inputs, outputs, len, accept)| Case {
        inputs,
        outputs,
        before: vec![42; len],
        after: vec![42; len],
        witness: tag.as_bytes().to_vec(),
        ..case(name, accept)
    })
    .collect()
}

#[path = "support/messages.rs"]
mod messages;
