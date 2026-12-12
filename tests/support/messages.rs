use super::*;

fn word(v: usize) -> Vec<u8> {
    u32::try_from(v).unwrap().to_le_bytes().to_vec()
}

fn table(fields: &[Vec<u8>]) -> Vec<u8> {
    let mut pos = 4 * (fields.len() + 1);
    let mut offsets = vec![];
    for field in fields {
        offsets.extend(word(pos));
        pos += field.len();
    }
    [word(pos), offsets, fields.concat()].concat()
}

fn bytes(v: &[u8]) -> Vec<u8> {
    [word(v.len()), v.to_vec()].concat()
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
enum Layout {
    Plain,
    NoWitness,
    Unrelated,
    OtherThenMatched,
    MatchedThenOther,
    Repeated,
    Conflicting,
    EmptyActions,
    OldLayout,
    Seal,
    Second,
    TwoMessages,
    InvalidTable,
    InvalidBytes,
    ShortThenMatched,
}

fn witnesses(ty: &packed::Script, tag: &[u8], layout: Layout) -> Vec<Vec<u8>> {
    use Layout::*;
    let action = |hash: Vec<u8>, tag: &[u8]| table(&[vec![0; 32], hash, bytes(tag)]);
    let hash = ty.calc_script_hash().as_slice().to_vec();
    let matched = action(hash.clone(), tag);
    let other = action(vec![0x31; 32], b"UNRELATED");
    let actions = match layout {
        NoWitness => return vec![],
        Unrelated => vec![other],
        OtherThenMatched => vec![other, matched],
        MatchedThenOther => vec![matched, other],
        Repeated => vec![matched.clone(), matched],
        Conflicting => vec![matched, action(hash, b"BURN")],
        EmptyActions => vec![],
        _ => vec![matched],
    };
    let message = table(&[table(&actions)]);
    let seal = if matches!(layout, Seal) { bytes(&[0x45; 65]) } else { bytes(&[]) };
    let inner = if matches!(layout, OldLayout) { table(&[seal, message]) } else { table(&[message, seal]) };
    let mut witness = [word(0xff000001), inner].concat();
    match layout {
        Second => vec![b"unrelated".to_vec(), witness],
        ShortThenMatched => vec![word(0xff000001), witness],
        TwoMessages => vec![witness.clone(), witness],
        InvalidTable => {
            witness[36] += 1;
            vec![witness]
        }
        InvalidBytes => {
            witness[112] += 1;
            vec![witness]
        }
        _ => vec![witness],
    }
}

fn run(elf: &[u8], c: &Case, layout: Layout) -> Value {
    let mut ctx = Context::new_with_deterministic_rng();
    let aux = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let lock = ctx.build_script(&aux, Bytes::new()).unwrap();
    let code = ctx.deploy_cell(Bytes::copy_from_slice(elf));
    let ty = ctx.build_script(&code, Bytes::new()).unwrap();
    let cell = |typed: bool| {
        packed::CellOutput::new_builder()
            .lock(lock.clone())
            .type_(typed.then(|| ty.clone()).pack())
            .capacity(30_000_000_000u64)
            .build()
    };
    let mut builder = TransactionBuilder::default();
    for i in 0..c.inputs.max(1) {
        let previous = ctx.create_cell(cell(i < c.inputs), Bytes::copy_from_slice(&c.before));
        builder = builder.input(packed::CellInput::new_builder().previous_output(previous).build());
    }
    for i in 0..c.outputs.max(1) {
        builder = builder.output(cell(i < c.outputs)).output_data(Bytes::copy_from_slice(&c.after).pack());
    }
    for w in witnesses(&ty, &c.witness, layout) {
        builder = builder.witness(Bytes::from(w).pack());
    }
    let tx = ctx.complete_tx(builder.build());
    let mut result = observe(&ctx, &tx, &ty, ScriptGroupType::Type, elf, c.accept);
    result["witnesses_sha256"] = json!(hex::encode(Sha256::digest(tx.data().witnesses().as_slice())));
    result
}

#[test]
fn message_first_replay() {
    use Layout::*;
    let compiled = cellscript::compile_file_with_entry_action(
        "src/message.cell",
        cellscript::CompileOptions { target: Some("riscv64-elf".into()), target_profile: Some("ckb".into()), ..Default::default() },
        "verify",
    )
    .unwrap();
    compiled.validate().unwrap();
    let reference = std::fs::read("target/upstream.elf").expect("run ./scripts/reference.sh");
    let translated = cellscript::strip_vm_abi_trailer(&compiled.artifact_bytes);
    let mut cases: Vec<_> = scenarios().into_iter().map(|c| (c, Plain)).collect();
    for (layout, tag, accept) in [
        (NoWitness, "SEND", true),
        (Unrelated, "SEND", true),
        (OtherThenMatched, "MINT", true),
        (OtherThenMatched, "SEND", false),
        (MatchedThenOther, "SEND", false),
        (Repeated, "MINT", true),
        (Conflicting, "MINT", false),
        (EmptyActions, "SEND", true),
        (OldLayout, "SEND", true),
        (Seal, "MINT", true),
        (Seal, "SEND", false),
        (Second, "SEND", false),
        (TwoMessages, "SEND", true),
        (InvalidTable, "SEND", true),
        (InvalidBytes, "SEND", true),
        (ShortThenMatched, "SEND", false),
    ] {
        cases.push((
            Case { inputs: 0, after: vec![42], witness: tag.as_bytes().to_vec(), ..case("message selection", accept) },
            layout,
        ));
    }
    let mut rows = vec![];
    for (c, layout) in cases {
        let tag = std::str::from_utf8(&c.witness).unwrap();
        eprintln!("{} {layout:?} {tag}", c.name);
        let upstream = run(&reference, &c, layout);
        let cellscript = run(translated, &c, layout);
        let expected = if c.accept { 0 } else { 5 };
        assert_eq!(upstream["exit"], expected);
        assert_eq!(cellscript["exit"], expected);
        assert_eq!(upstream["tx_bytes"], cellscript["tx_bytes"]);
        rows.push(json!({"name":c.name,"tag":tag,"layout":layout,"inputs":c.inputs,"outputs":c.outputs,
            "input_bytes":c.before.len(),"output_bytes":c.after.len(),"upstream":upstream,"cellscript":cellscript}));
    }
    std::fs::write("target/messages.json", serde_json::to_string_pretty(&rows).unwrap() + "\n").unwrap();
    let fixed = std::fs::read_to_string("docs/messages.json").unwrap();
    assert_eq!(serde_json::from_str::<Value>(&fixed).unwrap(), json!(rows));
}
