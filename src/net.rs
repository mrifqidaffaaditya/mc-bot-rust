use std::io::{ErrorKind, Read, Write};

use crate::packet_utils::{Buf, PacketError};
use crate::{packet_processors, Bot, Compression};

const MAX_READ_CHUNK: usize = 64 * 1024;

pub fn read_socket(bot: &mut Bot, buf: &mut Buf) -> bool {
    if bot.kicked {
        return false;
    }

    buf.ensure_writable(4096);
    match bot.stream.read(buf.writable_slice_mut()) {
        Ok(0) => {
            println!("{} peer closed socket", bot.name);
            bot.kicked = true;
            false
        }
        Ok(read) => {
            buf.advance_writer(read);
            buf.readable_len() < MAX_READ_CHUNK
        }
        Err(e) if e.kind() == ErrorKind::WouldBlock => false,
        Err(e) if e.kind() == ErrorKind::Interrupted => true,
        Err(e) => {
            println!("{} unable to read socket: {:?}", bot.name, e);
            bot.kicked = true;
            false
        }
    }
}

pub fn process_packet(
    bot: &mut Bot,
    packet_buf: &mut Buf,
    decompression_buf: &mut Buf,
    compression: &mut Compression,
) {
    packet_buf.clear();

    if bot.buffering_buf.readable_len() > 0 {
        packet_buf.write_bytes(bot.buffering_buf.readable_slice());
        bot.buffering_buf.clear();
    }

    while read_socket(bot, packet_buf) {}

    if bot.kicked {
        return;
    }

    while packet_buf.readable_len() > 0 {
        let (packet_len, len_prefix_size) = match packet_buf.peek_var_u32() {
            Ok(Some(v)) => v,
            Ok(None) => {
                save_remaining(packet_buf, &mut bot.buffering_buf);
                break;
            }
            Err(err) => {
                println!("{} invalid packet length prefix: {}", bot.name, err);
                bot.kicked = true;
                break;
            }
        };

        let packet_len = packet_len as usize;
        if packet_len == 0 {
            packet_buf.set_reader_index(packet_buf.reader_index() + len_prefix_size);
            continue;
        }

        let total_frame_len = len_prefix_size + packet_len;
        if packet_buf.readable_len() < total_frame_len {
            save_remaining(packet_buf, &mut bot.buffering_buf);
            break;
        }

        // Consume length prefix and frame end boundary.
        let body_start = packet_buf.reader_index() + len_prefix_size;
        let body_end = body_start + packet_len;
        packet_buf.set_reader_index(body_start);

        let result = if bot.compression_threshold >= 0 {
            handle_compressed_frame(
                bot,
                packet_buf,
                body_end,
                decompression_buf,
                compression,
            )
        } else {
            let saved_writer = packet_buf.writer_index();
            packet_buf.set_writer_index(body_end);
            let res = packet_processors::process_decode(packet_buf, bot, compression);
            packet_buf.set_writer_index(saved_writer);
            res
        };

        if let Err(err) = result {
            println!("{} packet decode error: {}", bot.name, err);
            bot.kicked = true;
            break;
        }

        packet_buf.set_reader_index(body_end);
        if bot.kicked {
            break;
        }
    }
}

fn handle_compressed_frame(
    bot: &mut Bot,
    packet_buf: &mut Buf,
    body_end: usize,
    decompression_buf: &mut Buf,
    compression: &mut Compression,
) -> Result<(), PacketError> {
    let (real_length, _) = packet_buf.read_var_u32()?;
    let payload_start = packet_buf.reader_index();
    if payload_start > body_end {
        return Err(PacketError::UnexpectedEof {
            needed: payload_start - body_end,
            available: 0,
        });
    }

    if real_length == 0 {
        let saved_writer = packet_buf.writer_index();
        packet_buf.set_writer_index(body_end);
        let res = packet_processors::process_decode(packet_buf, bot, compression);
        packet_buf.set_writer_index(saved_writer);
        res
    } else {
        let compressed = &packet_buf.written_slice()[payload_start..body_end];
        decompress_packet(real_length as usize, compressed, compression, decompression_buf)?;
        packet_processors::process_decode(decompression_buf, bot, compression)
    }
}

fn save_remaining(packet_buf: &mut Buf, buffering_buf: &mut Buf) {
    buffering_buf.clear();
    buffering_buf.write_bytes(packet_buf.readable_slice());
}

impl Bot {
    pub fn send_packet(&mut self, buf: Buf, compression: &mut Compression) {
        if self.kicked {
            return;
        }

        let prepared = if self.compression_threshold >= 0 {
            match packet_processors::PacketCompressor::process_write(buf, self, compression) {
                Ok(b) => b,
                Err(err) => {
                    println!("{} compression failed: {}", self.name, err);
                    self.kicked = true;
                    return;
                }
            }
        } else {
            buf
        };

        let framed = match packet_processors::PacketFramer::process_write(&prepared) {
            Ok(b) => b,
            Err(err) => {
                println!("{} framing failed: {}", self.name, err);
                self.kicked = true;
                return;
            }
        };

        if let Err(err) = self.stream.write_all(framed.readable_slice()) {
            self.kicked = true;
            println!("{} could not write to socket: {}", self.name, err);
        }
    }
}

pub fn decompress_packet(
    real_length: usize,
    compressed: &[u8],
    compression: &mut Compression,
    decompression_buf: &mut Buf,
) -> Result<(), PacketError> {
    decompression_buf.clear();
    decompression_buf.ensure_writable(real_length);

    let written = compression
        .decompressor
        .zlib_decompress(compressed, decompression_buf.writable_slice_mut())
        .map_err(|err| PacketError::Decompression(err.to_string()))?;

    if written != real_length {
        return Err(PacketError::LengthMismatch {
            expected: real_length,
            actual: written,
        });
    }

    decompression_buf.set_writer_index(real_length);
    Ok(())
}
