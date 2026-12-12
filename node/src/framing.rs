//! Local pre-signing policy for sharing a complete SighashAll slot.
//! This outer-layout check is independent of the on-chain action decoders.

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum Order {
    SealFirst,
    MessageFirst,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum Conflict {
    Position,
    Schema,
    Framing,
    SecondWriter,
    Payload,
}

#[derive(Copy, Clone)]
pub(crate) struct Claim<'a> {
    pub(crate) absolute: usize,
    pub(crate) order: Order,
    pub(crate) writer: bool,
    pub(crate) raw: &'a [u8],
}

fn size(bytes: &[u8], start: usize) -> Option<usize> {
    let n = bytes.get(start..start.checked_add(4)?)?;
    Some(u32::from_le_bytes(n.try_into().ok()?) as usize)
}

pub(crate) fn fields(raw: &[u8], order: Order) -> Option<(&[u8], &[u8])> {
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

pub(crate) fn share(writer: Claim<'_>, reader: Claim<'_>) -> Result<(), Conflict> {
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
