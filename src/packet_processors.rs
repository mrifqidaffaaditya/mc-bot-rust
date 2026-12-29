use libdeflater::Compressor;

use crate::packet_utils::{Buf, PacketError};
use crate::protocol;
use crate::states::{config, login, play, status};
use crate::{Bot, Compression, ProtocolState};

pub type PacketHandler =
    fn(buffer: &mut Buf, bot: &mut Bot, compression: &mut Compression) -> Result<(), PacketError>;

pub struct PacketFramer;
pub struct PacketCompressor;

pub fn lookup_packet(state: ProtocolState, packet_id: u32) -> Option<PacketHandler> {
    match state {
        ProtocolState::Status => match packet_id {
            protocol::status::s2c::STATUS_RESPONSE => Some(status::process_status_response),
            protocol::status::s2c::PONG_RESPONSE => Some(status::process_pong),
            _ => None,
        },

        ProtocolState::Login => match packet_id {
            protocol::login::s2c::DISCONNECT => Some(play::process_kick),
            protocol::login::s2c::ENCRYPTION_REQUEST => {
                Some(login::process_encryption_request_packet)
            }
            protocol::login::s2c::LOGIN_SUCCESS => Some(login::process_login_success_packet),
            protocol::login::s2c::SET_COMPRESSION => Some(login::process_set_compression_packet),
            protocol::login::s2c::LOGIN_PLUGIN_REQUEST => {
                Some(login::process_plugin_message_request)
            }
            protocol::login::s2c::COOKIE_REQUEST => Some(login::process_cookie_request_packet),
            _ => None,
        },

        ProtocolState::Config => match packet_id {
            protocol::config::s2c::COOKIE_REQUEST => Some(config::process_cookie_request_packet),
            protocol::config::s2c::DISCONNECT => Some(play::process_kick),
            protocol::config::s2c::FINISH_CONFIGURATION => {
                Some(config::process_finish_configuration)
            }
            protocol::config::s2c::KEEP_ALIVE => Some(config::process_keep_alive_packet),
            protocol::config::s2c::PING => Some(config::process_ping),
            protocol::config::s2c::ADD_RESOURCE_PACK => Some(config::process_resource_pack),
            protocol::config::s2c::TRANSFER => Some(config::process_transfer),
            protocol::config::s2c::SELECT_KNOWN_PACKS => Some(config::process_known_packs),
            _ => None,
        },

        ProtocolState::Play => match packet_id {
            protocol::play::s2c::COOKIE_REQUEST => Some(config::process_cookie_request_packet),
            protocol::play::s2c::DISCONNECT => Some(play::process_kick),
            protocol::play::s2c::KEEP_ALIVE => Some(play::process_keep_alive_packet),
            protocol::play::s2c::LOGIN => Some(play::process_join_game),
            protocol::play::s2c::SYNCHRONIZE_PLAYER_POSITION => Some(play::process_teleport),
            protocol::play::s2c::TRANSFER => Some(config::process_transfer),
            _ => None,
        },
    }
}

pub fn process_decode(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let (packet_id, _) = buffer.read_var_u32()?;
    if let Some(handler) = lookup_packet(bot.state, packet_id) {
        handler(buffer, bot, compression)?;
    }
    Ok(())
}

impl PacketFramer {
    pub fn process_write(payload: &Buf) -> Result<Buf, PacketError> {
        let size = payload.writer_index() as u32;
        let header_size = Buf::var_u32_size(size);
        if header_size > 3 {
            return Err(PacketError::HeaderTooLarge(size));
        }

        let mut target = Buf::with_capacity(size as usize + header_size);
        target.write_var_u32(size);
        target.write_bytes(payload.written_slice());
        Ok(target)
    }
}

impl PacketCompressor {
    pub fn process_write(
        payload: Buf,
        bot: &Bot,
        compression: &mut Compression,
    ) -> Result<Buf, PacketError> {
        let uncompressed = payload.written_slice();
        if uncompressed.len() as i32 >= bot.compression_threshold {
            let mut out = Buf::with_capacity(uncompressed.len() + 16);
            compress_packet(uncompressed, &mut compression.compressor, &mut out)?;
            Ok(out)
        } else {
            let mut out = Buf::with_capacity(uncompressed.len() + 1);
            out.write_var_u32(0);
            out.write_bytes(uncompressed);
            Ok(out)
        }
    }
}

pub fn compress_packet(
    uncompressed: &[u8],
    compressor: &mut Compressor,
    out: &mut Buf,
) -> Result<(), PacketError> {
    out.write_var_u32(uncompressed.len() as u32);
    let header_len = out.writer_index();
    let max_compressed = compressor.zlib_compress_bound(uncompressed.len());
    out.ensure_writable(max_compressed);

    let written = compressor
        .zlib_compress(uncompressed, out.writable_slice_mut())
        .map_err(|err| PacketError::Compression(err.to_string()))?;

    out.set_writer_index(header_len + written);
    Ok(())
}
