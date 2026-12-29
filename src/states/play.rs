use crate::packet_utils::{Buf, PacketError};
use crate::protocol;
use crate::{Bot, Compression};

/// Clientbound Keep Alive (play)
pub fn process_keep_alive_packet(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let id = buffer.read_u64()?;
    bot.send_packet(write_keep_alive_packet(id), compression);
    Ok(())
}

/// Disconnect (login / config / play)
pub fn process_kick(
    buffer: &mut Buf,
    bot: &mut Bot,
    _compression: &mut Compression,
) -> Result<(), PacketError> {
    let reason = buffer
        .read_sized_string()
        .unwrap_or("<non-utf8 or NBT disconnect reason>");
    println!("{} was kicked: {}", bot.name, reason);
    bot.kicked = true;
    Ok(())
}

/// Login (play)
pub fn process_join_game(
    buffer: &mut Buf,
    bot: &mut Bot,
    _compression: &mut Compression,
) -> Result<(), PacketError> {
    bot.entity_id = buffer.read_u32()?;
    Ok(())
}

/// Synchronize Player Position (1.21.2+ format with velocity + i32 flags)
pub fn process_teleport(
    buffer: &mut Buf,
    bot: &mut Bot,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let (id, _) = buffer.read_var_u32()?;
    let x = buffer.read_f64()?;
    let y = buffer.read_f64()?;
    let z = buffer.read_f64()?;
    let _vel_x = buffer.read_f64()?;
    let _vel_y = buffer.read_f64()?;
    let _vel_z = buffer.read_f64()?;
    let _yaw = buffer.read_f32()?;
    let _pitch = buffer.read_f32()?;
    let flags = buffer.read_i32()?;

    if flags & (1 << 0) == 0 {
        bot.x = x;
    } else {
        bot.x += x;
    }
    if flags & (1 << 1) == 0 {
        bot.y = y;
    } else {
        bot.y += y;
    }
    if flags & (1 << 2) == 0 {
        bot.z = z;
    } else {
        bot.z += z;
    }

    bot.send_packet(write_tele_confirm(id), compression);
    bot.teleported = true;
    Ok(())
}

/// Chat Message (serverbound)
pub fn write_chat_message(message: &str) -> Buf {
    let mut buf = Buf::with_capacity(message.len() + 32);
    buf.write_packet_id(protocol::play::c2s::CHAT_MESSAGE);
    buf.write_sized_str(message);

    // 1.19+ unsigned chat fields
    buf.write_u64(0); // timestamp
    buf.write_u64(0); // salt
    buf.write_bool(false); // has signature
    buf.write_var_u32(0); // message count
    buf.write_bytes(&[0; 3]); // acknowledged bitset
    buf.write_var_u32(0); // checksum
    buf
}

/// Swing Arm (serverbound)
pub fn write_animation(off_hand: bool) -> Buf {
    let mut buf = Buf::with_capacity(2);
    buf.write_packet_id(protocol::play::c2s::SWING_ARM);
    buf.write_var_u32(u32::from(off_hand));
    buf
}

/// Player Command (serverbound)
pub fn write_entity_action(entity_id: u32, action_id: u32, jump_boost: u32) -> Buf {
    let mut buf = Buf::with_capacity(12);
    buf.write_packet_id(protocol::play::c2s::PLAYER_COMMAND);
    buf.write_var_u32(entity_id);
    buf.write_var_u32(action_id);
    buf.write_var_u32(jump_boost);
    buf
}

/// Set Held Item (serverbound)
pub fn write_held_slot(slot: u16) -> Buf {
    let mut buf = Buf::with_capacity(3);
    buf.write_packet_id(protocol::play::c2s::SET_HELD_ITEM);
    buf.write_u16(slot);
    buf
}

/// Confirm Teleportation (serverbound)
pub fn write_tele_confirm(id: u32) -> Buf {
    let mut buf = Buf::with_capacity(6);
    buf.write_packet_id(protocol::play::c2s::CONFIRM_TELEPORTATION);
    buf.write_var_u32(id);
    buf
}

/// Serverbound Keep Alive (play)
pub fn write_keep_alive_packet(id: u64) -> Buf {
    let mut buf = Buf::with_capacity(9);
    buf.write_packet_id(protocol::play::c2s::KEEP_ALIVE);
    buf.write_u64(id);
    buf
}

pub fn write_current_pos(bot: &Bot) -> Buf {
    write_pos(bot.x, bot.y, bot.z, 0.0, 0.0)
}

/// Set Player Position and Rotation (serverbound)
pub fn write_pos(x: f64, y: f64, z: f64, yaw: f32, pitch: f32) -> Buf {
    let mut buf = Buf::with_capacity(34);
    buf.write_packet_id(protocol::play::c2s::SET_PLAYER_POSITION_AND_ROTATION);
    buf.write_f64(x);
    buf.write_f64(y);
    buf.write_f64(z);
    buf.write_f32(yaw);
    buf.write_f32(pitch);
    buf.write_u8(0); // flags (on_ground = false, horizontal_collision = false)
    buf
}
