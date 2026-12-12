// SPDX-License-Identifier: MIT
//! Independent signing domain vectors for the streaming API proposed in CellScript #145.
use serde_json::Value;
use std::collections::BTreeSet;

const DOMAINS: [&str; 9] = [
    "ckb-tcob-sighash",
    "ckb-tcob-sgohash",
    "ckb-tcob-otxhash",
    "ckb-sphincs+-msg",
    "ckb-sphincs+-sct",
    "ckb-mldsa-msg",
    "ckb-mldsa-sct",
    "ckb-falcon-msg",
    "ckb-falcon-sct",
];

fn parameter(input: &[u8]) -> Option<[u8; 16]> {
    let mut p = [0u8; 16];
    p.get_mut(..input.len())?.copy_from_slice(input);
    Some(p)
}

fn reference(domain: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut h = blake2b_ref::Blake2bBuilder::new(32).personal(domain).build();
    for part in parts {
        h.update(part);
    }
    let mut result = [0u8; 32];
    h.finalize(&mut result);
    result
}

fn simd(domain: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut h = blake2b_simd::Params::new().hash_length(32).personal(domain).to_state();
    for part in parts {
        h.update(part);
    }
    h.finalize().as_bytes().try_into().unwrap()
}

#[test]
fn compare_exact_and_streamed_digest_vectors() {
    let data: Value = serde_json::from_str(include_str!("../../docs/signing-vectors.json")).unwrap();
    assert_eq!(data["algorithm"], "BLAKE2b-256");
    let payloads: Vec<_> = data["payloads"].as_array().unwrap().iter().map(|v| hex::decode(v.as_str().unwrap()).unwrap()).collect();
    assert_eq!(payloads.iter().map(Vec::len).collect::<Vec<_>>(), [0, 3, 127, 128, 129, 257]);
    assert_eq!(payloads[1], b"abc");
    for p in &payloads[2..] {
        assert!(p.iter().enumerate().all(|(i, b)| *b == i as u8));
    }
    let rows = data["vectors"].as_array().unwrap();
    assert_eq!(rows.len(), DOMAINS.len());
    let mut seen = BTreeSet::new();
    for (domain, row) in DOMAINS.into_iter().zip(rows) {
        assert_eq!(row["domain"], domain);
        let d = domain.as_bytes();
        let canonical = parameter(d).unwrap();
        assert!(seen.insert(canonical));
        assert_eq!(hex::encode(canonical), row["parameter"]);
        let outputs = row["digests"].as_array().unwrap();
        assert_eq!(outputs.len(), payloads.len());
        for (payload, digest) in payloads.iter().zip(outputs) {
            let expected: [u8; 32] = hex::decode(digest.as_str().unwrap()).unwrap().try_into().unwrap();
            assert_eq!(reference(d, &[payload]), expected);
            assert_eq!(simd(d, &[payload]), expected);
            assert_ne!(reference(b"ckb-default-hash", &[d, payload]), expected);
            for i in 0..=payload.len() {
                let (a, b) = payload.split_at(i);
                assert_eq!(reference(&canonical, &[a, &[], b]), expected);
                assert_eq!(simd(&canonical, &[a, &[], b]), expected);
            }
        }
    }
}

#[test]
fn parameter_identity_is_distinct_from_source_spelling() {
    // Reject overlong input at the boundary before either library is invoked.
    assert!(parameter(&[0; 17]).is_none());
    for name in DOMAINS.into_iter().filter(|n| n.len() < 16) {
        let original = name.as_bytes();
        let alias = [original, &[0]].concat();
        assert_ne!(alias, original);
        assert_eq!(parameter(&alias), parameter(original));
        let expected = reference(original, &[b"abc"]);
        assert_eq!(reference(&alias, &[b"abc"]), expected);
        assert_eq!(simd(&alias, &[b"abc"]), expected);
    }
    // Byte chunk boundaries have no inherent framing.
    let d = b"ckb-tcob-sighash";
    assert_eq!(reference(d, &[b"a", b"bc"]), reference(d, &[b"ab", b"c"]));
    assert_ne!(
        reference(d, &[&1u32.to_le_bytes(), b"a", &2u32.to_le_bytes(), b"bc"]),
        reference(d, &[&2u32.to_le_bytes(), b"ab", &1u32.to_le_bytes(), b"c"])
    );
}
