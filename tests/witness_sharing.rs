//! Local pre-signing policy for sharing a complete SighashAll slot.
//! This outer-layout check is independent of the on-chain action decoders.
use serde_json::Value;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum Order {
    SealFirst,
    MessageFirst,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum Conflict {
    Position,
    Schema,
    Framing,
    SecondWriter,
    Payload,
}

#[derive(Copy, Clone)]
struct Claim<'a> {
    absolute: usize,
    order: Order,
    writer: bool,
    raw: &'a [u8],
}

fn size(bytes: &[u8], start: usize) -> Option<usize> {
    let n = bytes.get(start..start.checked_add(4)?)?;
    Some(u32::from_le_bytes(n.try_into().ok()?) as usize)
}

fn fields(raw: &[u8], order: Order) -> Option<(&[u8], &[u8])> {
    if size(raw, 0)? != 0xff000001 || size(raw, 4)? != raw.len() - 4 || size(raw, 8)? != 12 {
        return None;
    }
    let split = size(raw, 12)?.checked_add(4)?;
    let a = raw.get(16..split)?;
    let b = raw.get(split..)?;
    let (message, seal) = match order {
        Order::SealFirst => (b, a),
        Order::MessageFirst => (a, b),
    };
    if size(seal, 0)?.checked_add(4)? != seal.len()
        || size(message, 0)? != message.len()
        || size(message, 4)? != 8
        || size(message, 8)? != message.len() - 8
    {
        return None;
    }
    Some((message, &seal[4..]))
}

fn share(writer: Claim<'_>, reader: Claim<'_>) -> Result<(), Conflict> {
    if writer.absolute != reader.absolute {
        return Err(Conflict::Position);
    }
    if writer.order != reader.order {
        return Err(Conflict::Schema);
    }
    if !writer.writer || reader.writer {
        return Err(Conflict::SecondWriter);
    }
    fields(writer.raw, writer.order).ok_or(Conflict::Framing)?;
    fields(reader.raw, reader.order).ok_or(Conflict::Framing)?;
    if reader.raw != writer.raw {
        return Err(Conflict::Payload);
    }
    Ok(())
}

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
