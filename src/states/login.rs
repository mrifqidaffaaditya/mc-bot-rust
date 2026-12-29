use crate::packet_utils::{Buf, PacketError};
use crate::protocol;
use crate::states::config;
use crate::{Bot, Compression, ProtocolState};

/// Handshake (C2S 0x00)
pub fn write_handshake_packet(
    protocol_version: u32,
    server_address: &str,
    server_port: u16,
    next_state: u32,
) -> Buf {
    let mut buf = Buf::with_capacity(server_address.len() + 12);
    buf.write_packet_id(protocol::login::c2s::HANDSHAKE);
    buf.write_var_u32(protocol_version);
    buf.write_sized_str(server_address);
    buf.write_u16(server_port);
    buf.write_var_u32(next_state);
    buf
}

/// Login Start (C2S 0x00)
pub fn write_login_start_packet(username: &str, uuid: u128) -> Buf {
    let mut buf = Buf::with_capacity(username.len() + 20);
    buf.write_packet_id(protocol::login::c2s::LOGIN_START);
    buf.write_sized_str(username);
    buf.write_u128(uuid);
    buf
}

/// Login Plugin Response (C2S 0x02)
pub fn write_plugin_message_response(message_id: u32) -> Buf {
    let mut buf = Buf::with_capacity(8);
    buf.write_packet_id(protocol::login::c2s::LOGIN_PLUGIN_RESPONSE);
    buf.write_var_u32(message_id);
    buf.write_bool(false);
    buf
}

/// Login Acknowledged (C2S 0x03)
pub fn write_login_acknowledged() -> Buf {
    let mut buf = Buf::with_capacity(1);
    buf.write_packet_id(protocol::login::c2s::LOGIN_ACKNOWLEDGED);
    buf
}

/// Cookie Response (C2S 0x04)
pub fn write_cookie_response(identifier: &str) -> Buf {
    let mut buf = Buf::with_capacity(identifier.len() + 4);
    buf.write_packet_id(protocol::login::c2s::COOKIE_RESPONSE);
    buf.write_sized_str(identifier);
    buf.write_bool(false);
    buf
}

/// Encryption Request (S2C 0x01)
pub fn process_encryption_request_packet(
    _buffer: &mut Buf,
    bot: &mut Bot,
    _compression: &mut Compression,
) -> Result<(), PacketError> {
    println!(
        "{}: server requested encryption (online mode is not supported)",
        bot.name
    );
    bot.kicked = true;
    Ok(())
}

/// Login Success (S2C 0x02)
pub fn process_login_success_packet(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let _uuid = buffer.read_u128()?;
    let _name = buffer.read_sized_string()?;
    let (properties_count, _) = buffer.read_var_u32()?;
    for _ in 0..properties_count {
        let _prop_name = buffer.read_sized_string()?;
        let _prop_value = buffer.read_sized_string()?;
        let is_signed = buffer.read_u8()? != 0;
        if is_signed {
            let _signature = buffer.read_sized_string()?;
        }
    }

    bot.state = ProtocolState::Config;
    bot.send_packet(write_login_acknowledged(), compression);
    bot.send_packet(config::write_client_settings(), compression);
    Ok(())
}

/// Set Compression (S2C 0x03)
pub fn process_set_compression_packet(
    buffer: &mut Buf,
    bot: &mut Bot,
    _compression: &mut Compression,
) -> Result<(), PacketError> {
    let (threshold, _) = buffer.read_var_u32()?;
    bot.compression_threshold = threshold as i32;
    Ok(())
}

/// Login Plugin Request (S2C 0x04)
pub fn process_plugin_message_request(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let (message_id, _) = buffer.read_var_u32()?;
    bot.send_packet(write_plugin_message_response(message_id), compression);
    Ok(())
}

/// Cookie Request (login) (S2C 0x05)
pub fn process_cookie_request_packet(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let identifier = buffer.read_sized_string()?.to_owned();
    bot.send_packet(write_cookie_response(&identifier), compression);
    Ok(())
}
