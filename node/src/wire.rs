//! Molecule encoders and signing for the pinned message-first PoC only.
use super::*;

const ALL: usize = 0xff000001;
const ONLY: usize = 0xff000002;
const OTX: usize = 0xff000003;
const START: usize = 0xff000004;

pub fn word(n: usize) -> Vec<u8> {
    u32::try_from(n).expect("fixture fits a Molecule count").to_le_bytes().to_vec()
}

pub fn table(fields: &[Vec<u8>]) -> Vec<u8> {
    let mut cursor = 4 * (1 + fields.len());
    let mut offsets = Vec::new();
    for field in fields {
        offsets.extend(word(cursor));
        cursor += field.len();
    }
    [word(cursor), offsets, fields.concat()].concat()
}

fn bytes(data: &[u8]) -> Vec<u8> {
    [word(data.len()), data.to_vec()].concat()
}

pub fn message(actions: &[(&Value, &[u8])]) -> Result<Vec<u8>> {
    let mut items = Vec::new();
    for (target, payload) in actions {
        items.push(table(&[vec![0; 32], script(target)?.calc_script_hash().as_slice().to_vec(), bytes(payload)]));
    }
    Ok(table(&[table(&items)]))
}

pub fn layout(msg: Option<&[u8]>, seal: &[u8]) -> Vec<u8> {
    match msg {
        Some(m) => [word(ALL), table(&[m.to_vec(), bytes(seal)])].concat(),
        None => [word(ONLY), table(&[bytes(seal)])].concat(),
    }
}

pub fn packed_tx(value: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(value.clone())?.into())
}

fn resolved(source: Source<'_>) -> Result<(packed::CellOutput, Vec<u8>)> {
    let (receipt, index) = source;
    let out = &receipt["tx"]["outputs"][index];
    let data = receipt["tx"]["outputs_data"][index].as_str().context("missing input data")?;
    Ok((serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone())?.into(), decode_hex(data)?))
}

fn seal(personal: &[u8], preimage: &[u8], key: &SecretKey) -> Vec<u8> {
    let mut state = blake2b_ref::Blake2bBuilder::new(32).personal(personal).build();
    state.update(preimage);
    let mut digest = [0; 32];
    state.finalize(&mut digest);
    let (id, compact) = Secp256k1::new().sign_ecdsa_recoverable(&Message::from_digest(digest), key).serialize_compact();
    let mut seal = compact.to_vec();
    seal.push(i32::from(id) as u8);
    seal
}

// Only the first input in each Lock group carries a seal. All groups sign one digest.
pub fn sign(
    tx: &mut Value,
    sources: &[Source<'_>],
    groups: &[(usize, &SecretKey)],
    action: Option<(usize, &[u8])>,
    extra: &[u8],
) -> Result<()> {
    sign_extras(tx, sources, groups, action, &[extra])
}

pub fn sign_extras(
    tx: &mut Value,
    sources: &[Source<'_>],
    groups: &[(usize, &SecretKey)],
    action: Option<(usize, &[u8])>,
    extras: &[&[u8]],
) -> Result<()> {
    let p = packed_tx(tx)?;
    ensure!(sources.len() == p.raw().inputs().len());
    let mut preimage = Vec::new();
    let personal = if let Some((at, msg)) = action {
        ensure!(groups.iter().any(|(i, _)| *i == at));
        preimage.extend(msg);
        b"ckb-tcob-sighash"
    } else {
        b"ckb-tcob-sgohash"
    };
    preimage.extend(p.calc_tx_hash().as_slice());
    for &source in sources {
        let (cell, data) = resolved(source)?;
        preimage.extend(cell.as_slice());
        preimage.extend(bytes(&data));
    }
    for extra in extras {
        preimage.extend(bytes(extra));
    }
    let mut w = vec![String::from("0x"); sources.len()];
    for &(index, key) in groups {
        let msg = action.filter(|(at, _)| *at == index).map(|(_, m)| m);
        w[index] = hex0x(&layout(msg, &seal(personal, &preimage, key)));
    }
    w.extend(extras.iter().map(|extra| hex0x(extra)));
    tx["witnesses"] = json!(w);
    Ok(())
}

pub fn segment(msg: &[u8], lock_hash: &[u8], signature: &[u8], deps: usize) -> Vec<u8> {
    let pair = table(&[lock_hash.to_vec(), bytes(signature)]);
    let body = table(&[word(1), word(1), word(deps), word(0), msg.to_vec(), table(&[pair])]);
    [word(OTX), body].concat()
}

pub fn start() -> Vec<u8> {
    [word(START), table(&[word(0), word(0), word(0), word(0)])].concat()
}

// One OTX segment, one signing key. The prefix exists before a second range is proposed.
pub fn sign_segment(tx: &Value, source: Source<'_>, i: usize, key: &SecretKey) -> Result<String> {
    let raw = packed_tx(tx)?.raw();
    ensure!(i < 2 && raw.inputs().len() == i + 1 && raw.outputs().len() == i + 1 && raw.outputs_data().len() == i + 1);
    ensure!(raw.header_deps().is_empty() && matches!(raw.cell_deps().len(), 3 | 4));
    ensure!(tx["inputs"][i]["previous_output"] == funding_cell_out_point(&input(source.0, source.1 as u64))?);
    let (cell, data) = resolved(source)?;
    ensure!(cell.lock().args().raw_data().as_ref() == &ckb_hash(&key.public_key(&Secp256k1::new()).serialize())[..20]);
    let lock = cell.lock().calc_script_hash();
    let msg = message(&[])?;
    let deps = if i == 0 { raw.cell_deps().len() } else { 0 };
    let mut digest = msg.clone();
    digest.extend(word(1));
    digest.extend(raw.inputs().get(i).unwrap().as_slice());
    digest.extend(cell.as_slice());
    digest.extend(bytes(&data));
    digest.extend(word(1));
    digest.extend(raw.outputs().get(i).unwrap().as_slice());
    digest.extend(raw.outputs_data().get(i).unwrap().as_slice());
    digest.extend(word(deps));
    for dep in raw.cell_deps().into_iter().take(deps) {
        digest.extend(dep.as_slice());
    }
    digest.extend(word(0));
    let signature = seal(b"ckb-tcob-otxhash", &digest, key);
    Ok(hex0x(&segment(&msg, lock.as_slice(), &signature, deps)))
}

// Explicit profile for two agreed orders. The second participant receives the
// first signed prefix and the agreed final body, never the first private key.
pub fn extend_order(prefix: &Value, mut body: Value, source: Source<'_>, key: &SecretKey) -> Result<Value> {
    let first = packed_tx(prefix)?;
    let approved = first.witnesses();
    ensure!(approved.len() == 2 && approved.get(0).unwrap().raw_data().as_ref() == start());
    ensure!(body["witnesses"] == json!([]));
    let mut smaller = body.clone();
    for field in ["inputs", "outputs", "outputs_data"] {
        let values = smaller[field].as_array_mut().context("OTX list")?;
        ensure!(values.len() == 2);
        values.pop();
    }
    smaller["witnesses"] = prefix["witnesses"].clone();
    ensure!(smaller == *prefix, "extension changes the original segment");
    let seal = sign_segment(&body, source, 1, key)?;
    body["witnesses"] = json!([prefix["witnesses"][0], prefix["witnesses"][1], seal]);
    Ok(body)
}
