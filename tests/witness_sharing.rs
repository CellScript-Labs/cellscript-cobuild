#[path = "../node/src/framing.rs"]
mod framing;
use framing::*;
use serde_json::Value;

#[test]
fn two_committed_mints_require_distinct_layouts() {
    let docs: Value = serde_json::from_str(include_str!("../docs/signed.json")).unwrap();
    let mint = &docs["original"]["mint"];
    assert_eq!(mint["status"]["status"], "committed");
    let decode = |text: &str| hex::decode(text.trim().strip_prefix("0x").unwrap()).unwrap();
    let earlier = decode(include_str!("support/spore-mint.hex"));
    let later = decode(mint["tx"]["witnesses"][1].as_str().unwrap());
    assert_eq!(earlier[..4], later[..4]);
    let old = Claim { absolute: 1, order: Order::SealFirst, writer: true, raw: &earlier };
    let new = Claim { absolute: 1, order: Order::MessageFirst, writer: true, raw: &later };
    for (a, b, message_len, seal_len) in [(old, new, 261, 0), (new, old, 104, 65)] {
        let (message, seal) = fields(a.raw, a.order).unwrap();
        assert_eq!((message.len(), seal.len()), (message_len, seal_len));
        assert!(fields(a.raw, b.order).is_none());
        let read = Claim { writer: false, ..a };
        assert_eq!(share(a, read), Ok(()));
        assert_eq!(share(a, Claim { writer: false, ..b }), Err(Conflict::Schema));
        assert_eq!(share(a, Claim { order: b.order, ..read }), Err(Conflict::Schema));
        assert_eq!(share(a, a), Err(Conflict::SecondWriter));
        assert_eq!(share(a, Claim { absolute: 0, ..read }), Err(Conflict::Position));
        let mut changed = a.raw.to_vec();
        *changed.last_mut().unwrap() ^= 1;
        assert_eq!(share(a, Claim { raw: &changed, ..read }), Err(Conflict::Payload));
        for i in 0..a.raw.len() {
            assert_eq!(share(a, Claim { raw: &a.raw[..i], ..read }), Err(Conflict::Framing));
        }
    }
}
