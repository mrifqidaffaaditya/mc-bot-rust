use crate::packet_utils::{Buf, PacketError};
use crate::protocol;
use crate::{Bot, Compression, ProtocolState};

const VIEW_DISTANCE: u8 = 10;

/// Cookie Request (configuration / play)
pub fn process_cookie_request_packet(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let identifier = buffer.read_sized_string()?.to_owned();
    bot.send_packet(write_cookie_response(&identifier), compression);
    Ok(())
}

/// Finish Configuration (S2C)
pub fn process_finish_configuration(
    _buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    bot.send_packet(write_acknowledge_configuration(), compression);
    bot.state = ProtocolState::Play;
    Ok(())
}

/// Clientbound Keep Alive (configuration)
pub fn process_keep_alive_packet(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let id = buffer.read_u64()?;
    bot.send_packet(write_keep_alive_packet(id), compression);
    Ok(())
}

/// Ping (configuration)
pub fn process_ping(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let id = buffer.read_u32()?;
    bot.send_packet(write_pong(id), compression);
    Ok(())
}

/// Add Resource Pack (configuration)
pub fn process_resource_pack(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let uuid = buffer.read_u128()?;
    bot.send_packet(write_acknowledge_resource_pack(uuid), compression);
    Ok(())
}

/// Transfer (configuration / play)
pub fn process_transfer(
    buffer: &mut Buf,
    bot: &mut Bot,
    _compression: &mut Compression,
) -> Result<(), PacketError> {
    let address = buffer.read_sized_string()?.to_owned();
    let (port, _) = buffer.read_var_u32()?;
    println!(
        "{}: server requested transfer to {}:{} (not implemented)",
        bot.name, address, port
    );
    bot.kicked = true;
    Ok(())
}

/// Select Known Packs (configuration)
pub fn process_known_packs(
    _buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    bot.send_packet(write_known_packets(), compression);
    Ok(())
}

pub fn write_cookie_response(identifier: &str) -> Buf {
    let mut buf = Buf::with_capacity(identifier.len() + 4);
    buf.write_packet_id(protocol::config::c2s::COOKIE_RESPONSE);
    buf.write_sized_str(identifier);
    buf.write_bool(false);
    buf
}

pub fn write_acknowledge_configuration() -> Buf {
    let mut buf = Buf::with_capacity(1);
    buf.write_packet_id(protocol::config::c2s::FINISH_CONFIGURATION);
    buf
}

pub fn write_keep_alive_packet(id: u64) -> Buf {
    let mut buf = Buf::with_capacity(9);
    buf.write_packet_id(protocol::config::c2s::KEEP_ALIVE);
    buf.write_u64(id);
    buf
}

pub fn write_pong(id: u32) -> Buf {
    let mut buf = Buf::with_capacity(5);
    buf.write_packet_id(protocol::config::c2s::PONG);
    buf.write_u32(id);
    buf
}

pub fn write_acknowledge_resource_pack(id: u128) -> Buf {
    let mut buf = Buf::with_capacity(18);
    buf.write_packet_id(protocol::config::c2s::RESOURCE_PACK_RESPONSE);
    buf.write_u128(id);
    buf.write_var_u32(3); // Accepted
    buf
}

pub fn write_known_packets() -> Buf {
    let mut buf = Buf::with_capacity(2);
    buf.write_packet_id(protocol::config::c2s::SELECT_KNOWN_PACKS);
    buf.write_var_u32(0);
    buf
}

/// Client Information (configuration)
pub fn write_client_settings() -> Buf {
    let mut buf = Buf::with_capacity(24);
    buf.write_packet_id(protocol::config::c2s::CLIENT_INFORMATION);
    buf.write_sized_str("en_US"); // locale
    buf.write_u8(VIEW_DISTANCE); // view distance
    buf.write_var_u32(0); // chat mode: enabled
    buf.write_bool(true); // chat colors
    buf.write_u8(0xFF); // displayed skin parts
    buf.write_var_u32(1); // main hand: right
    buf.write_bool(false); // enable text filtering
    buf.write_bool(true); // allow server listing
    buf.write_var_u32(0); // particle status: all
    buf
}
