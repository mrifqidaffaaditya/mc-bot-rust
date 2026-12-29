use crate::packet_utils::{Buf, PacketError};
use crate::protocol;
use crate::{Bot, Compression};

/// Status Response (S2C 0x00)
pub fn process_status_response(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let response = buffer.read_sized_string()?;
    println!("status response: {}", response);

    // Follow up with a ping packet to measure round-trip time / verify pong.
    bot.send_packet(write_ping(1337), compression);
    Ok(())
}

/// Pong Response (S2C 0x01)
/// Note: Payload is a 64-bit integer (Long), not a string.
pub fn process_pong(
    buffer: &mut Buf,
    bot: &mut Bot,
    _compression: &mut Compression,
) -> Result<(), PacketError> {
    let payload = buffer.read_u64()?;
    println!("pong response: {}", payload);
    bot.kicked = true;
    Ok(())
}

/// Status Request (C2S 0x00)
pub fn write_status_request() -> Buf {
    let mut buf = Buf::with_capacity(1);
    buf.write_packet_id(protocol::status::c2s::STATUS_REQUEST);
    buf
}

/// Ping Request (C2S 0x01)
pub fn write_ping(payload: u64) -> Buf {
    let mut buf = Buf::with_capacity(9);
    buf.write_packet_id(protocol::status::c2s::PING_REQUEST);
    buf.write_u64(payload);
    buf
}
