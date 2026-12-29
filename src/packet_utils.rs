use std::io::{self, Write};
use std::str;

/// Errors that can occur while reading or decoding a Minecraft packet buffer.
#[derive(Debug)]
pub enum PacketError {
    UnexpectedEof { needed: usize, available: usize },
    VarIntTooLong,
    InvalidUtf8(str::Utf8Error),
    LengthMismatch { expected: usize, actual: usize },
    Decompression(String),
    Compression(String),
    HeaderTooLarge(u32),
}

impl std::fmt::Display for PacketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PacketError::UnexpectedEof { needed, available } => {
                write!(
                    f,
                    "unexpected EOF: needed {} bytes, {} available",
                    needed, available
                )
            }
            PacketError::VarIntTooLong => write!(f, "VarInt exceeds 5 bytes"),
            PacketError::InvalidUtf8(err) => write!(f, "invalid UTF-8 string: {}", err),
            PacketError::LengthMismatch { expected, actual } => {
                write!(
                    f,
                    "decompressed length mismatch: expected {}, got {}",
                    expected, actual
                )
            }
            PacketError::Decompression(msg) => write!(f, "decompression error: {}", msg),
            PacketError::Compression(msg) => write!(f, "compression error: {}", msg),
            PacketError::HeaderTooLarge(size) => {
                write!(f, "packet length header too large: {} bytes", size)
            }
        }
    }
}

impl std::error::Error for PacketError {}

/// Safe, zero-`unsafe` growable byte buffer with separate read and write cursors.
pub struct Buf {
    buffer: Vec<u8>,
    read_index: usize,
    write_index: usize,
}

impl Buf {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            read_index: 0,
            write_index: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
            read_index: 0,
            write_index: 0,
        }
    }

    pub fn clear(&mut self) {
        self.read_index = 0;
        self.write_index = 0;
    }

    pub fn reader_index(&self) -> usize {
        self.read_index
    }

    pub fn writer_index(&self) -> usize {
        self.write_index
    }

    pub fn set_reader_index(&mut self, index: usize) {
        self.read_index = index.min(self.write_index);
    }

    pub fn set_writer_index(&mut self, index: usize) {
        if index > self.buffer.len() {
            self.buffer.resize(index, 0);
        }
        self.write_index = index;
        if self.read_index > self.write_index {
            self.read_index = self.write_index;
        }
    }

    pub fn readable_len(&self) -> usize {
        self.write_index.saturating_sub(self.read_index)
    }

    pub fn readable_slice(&self) -> &[u8] {
        &self.buffer[self.read_index..self.write_index]
    }

    pub fn written_slice(&self) -> &[u8] {
        &self.buffer[..self.write_index]
    }

    pub fn writable_slice_mut(&mut self) -> &mut [u8] {
        &mut self.buffer[self.write_index..]
    }

    pub fn ensure_writable(&mut self, additional: usize) {
        let required = self.write_index + additional;
        if required > self.buffer.len() {
            let new_len = required.max(self.buffer.len().saturating_mul(2)).max(64);
            self.buffer.resize(new_len, 0);
        }
    }

    pub fn advance_writer(&mut self, distance: usize) {
        self.write_index = (self.write_index + distance).min(self.buffer.len());
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let required = self.write_index + bytes.len();
        if required > self.buffer.len() {
            self.buffer.resize(required, 0);
        }
        self.buffer[self.write_index..required].copy_from_slice(bytes);
        self.write_index = required;
    }

    pub fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_be_bytes());
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_be_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_be_bytes());
    }

    pub fn write_u128(&mut self, value: u128) {
        self.write_bytes(&value.to_be_bytes());
    }

    pub fn write_f32(&mut self, value: f32) {
        self.write_u32(value.to_bits());
    }

    pub fn write_f64(&mut self, value: f64) {
        self.write_u64(value.to_bits());
    }

    pub fn write_var_u32(&mut self, mut value: u32) {
        loop {
            let mut byte = (value as u8) & 0b0111_1111;
            value >>= 7;
            if value != 0 {
                byte |= 0b1000_0000;
            }
            self.write_u8(byte);
            if value == 0 {
                break;
            }
        }
    }

    pub fn write_sized_str(&mut self, value: &str) {
        let bytes = value.as_bytes();
        self.write_var_u32(bytes.len() as u32);
        self.write_bytes(bytes);
    }

    pub fn write_packet_id(&mut self, id: u32) {
        self.write_var_u32(id);
    }

    pub fn read_u8(&mut self) -> Result<u8, PacketError> {
        if self.readable_len() < 1 {
            return Err(PacketError::UnexpectedEof {
                needed: 1,
                available: self.readable_len(),
            });
        }
        let value = self.buffer[self.read_index];
        self.read_index += 1;
        Ok(value)
    }

    pub fn read_u16(&mut self) -> Result<u16, PacketError> {
        let bytes = self.read_exact_array::<2>()?;
        Ok(u16::from_be_bytes(bytes))
    }

    pub fn read_u32(&mut self) -> Result<u32, PacketError> {
        let bytes = self.read_exact_array::<4>()?;
        Ok(u32::from_be_bytes(bytes))
    }

    pub fn read_i32(&mut self) -> Result<i32, PacketError> {
        let bytes = self.read_exact_array::<4>()?;
        Ok(i32::from_be_bytes(bytes))
    }

    pub fn read_u64(&mut self) -> Result<u64, PacketError> {
        let bytes = self.read_exact_array::<8>()?;
        Ok(u64::from_be_bytes(bytes))
    }

    pub fn read_u128(&mut self) -> Result<u128, PacketError> {
        let bytes = self.read_exact_array::<16>()?;
        Ok(u128::from_be_bytes(bytes))
    }

    pub fn read_f32(&mut self) -> Result<f32, PacketError> {
        Ok(f32::from_bits(self.read_u32()?))
    }

    pub fn read_f64(&mut self) -> Result<f64, PacketError> {
        Ok(f64::from_bits(self.read_u64()?))
    }

    pub fn read_bytes(&mut self, length: usize) -> Result<&[u8], PacketError> {
        let available = self.readable_len();
        if available < length {
            return Err(PacketError::UnexpectedEof {
                needed: length,
                available,
            });
        }
        let start = self.read_index;
        self.read_index += length;
        Ok(&self.buffer[start..self.read_index])
    }

    pub fn read_sized_string(&mut self) -> Result<&str, PacketError> {
        let (length, _) = self.read_var_u32()?;
        let bytes = self.read_bytes(length as usize)?;
        str::from_utf8(bytes).map_err(PacketError::InvalidUtf8)
    }

    pub fn read_var_u32(&mut self) -> Result<(u32, usize), PacketError> {
        let mut num_read = 0usize;
        let mut result = 0u32;
        loop {
            let byte = self.read_u8()? as u32;
            result |= (byte & 0b0111_1111).wrapping_shl((7 * num_read) as u32);
            num_read += 1;
            if num_read > 5 {
                return Err(PacketError::VarIntTooLong);
            }
            if byte & 0b1000_0000 == 0 {
                return Ok((result, num_read));
            }
        }
    }

    /// Peeks a VarInt from the start of the unread region without consuming it.
    /// Returns `Ok(None)` if the VarInt is incomplete.
    pub fn peek_var_u32(&self) -> Result<Option<(u32, usize)>, PacketError> {
        let slice = self.readable_slice();
        let mut result = 0u32;
        for (idx, &byte) in slice.iter().enumerate() {
            if idx >= 5 {
                return Err(PacketError::VarIntTooLong);
            }
            result |= ((byte & 0b0111_1111) as u32).wrapping_shl((7 * idx) as u32);
            if byte & 0b1000_0000 == 0 {
                return Ok(Some((result, idx + 1)));
            }
        }
        Ok(None)
    }

    fn read_exact_array<const N: usize>(&mut self) -> Result<[u8; N], PacketError> {
        let slice = self.read_bytes(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }

    pub fn var_u32_size(num: u32) -> usize {
        if num & 0xFFFF_FF80 == 0 {
            1
        } else if num & 0xFFFF_C000 == 0 {
            2
        } else if num & 0xFFE0_0000 == 0 {
            3
        } else if num & 0xF000_0000 == 0 {
            4
        } else {
            5
        }
    }
}

impl Default for Buf {
    fn default() -> Self {
        Self::new()
    }
}

impl Write for Buf {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write_bytes(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
