// Little-endian byte cursor, ported from brut.util.BinaryDataInputStream.
use std::io::{self, Read};

pub struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

#[derive(Debug)]
pub enum CursorError {
    Eof,
}

impl<'a> Cursor<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Cursor { data, pos: 0 }
    }

    pub fn position(&self) -> u64 {
        self.pos as u64
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn available(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn jump_to(&mut self, pos: u64) {
        self.pos = pos as usize;
    }

    pub fn read_u16(&mut self) -> io::Result<u16> {
        if self.pos + 2 > self.data.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "read_u16"));
        }
        let v = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    pub fn read_u8(&mut self) -> io::Result<u8> {
        if self.pos >= self.data.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "read_u8"));
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    pub fn read_i32(&mut self) -> io::Result<i32> {
        if self.pos + 4 > self.data.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "read_i32"));
        }
        let mut b = [0u8; 4];
        b.copy_from_slice(&self.data[self.pos..self.pos + 4]);
        self.pos += 4;
        Ok(i32::from_le_bytes(b))
    }

    pub fn read_u32(&mut self) -> io::Result<u32> {
        self.read_i32().map(|v| v as u32)
    }

    pub fn read_bytes(&mut self, len: usize) -> io::Result<&'a [u8]> {
        if self.pos + len > self.data.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "read_bytes"));
        }
        let s = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(s)
    }

    pub fn read_bytes_vec(&mut self, len: usize) -> io::Result<Vec<u8>> {
        Ok(self.read_bytes(len)?.to_vec())
    }

    pub fn skip_io(&mut self, len: usize) -> std::io::Result<()> {
        self.skip(len)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, e))
    }

    pub fn skip(&mut self, len: usize) -> Result<(), String> {
        if self.pos + len > self.data.len() {
            // Java skipBytes skips what it can.
            self.pos = self.data.len();
            return Ok(());
        }
        self.pos += len;
        Ok(())
    }

    /// Reads a fixed-size UTF-16 string, trimming at the first NUL.
    pub fn read_utf16(&mut self, chars: usize) -> io::Result<String> {
        let mut units: Vec<u16> = Vec::with_capacity(chars);
        for _ in 0..chars {
            let unit = self.read_u16()?;
            if unit == 0 {
                // Skip the remaining units.
                self.skip_io((chars - units.len() - 1) * 2)?;
                break;
            }
            units.push(unit);
        }
        Ok(decode_utf16(&units))
    }

    pub fn read_ascii(&mut self, len: usize) -> io::Result<String> {
        // Java BinaryDataInputStream.readAscii stops at NUL and skips the rest.
        let bytes = self.read_bytes(len)?;
        let n = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(bytes[..n].iter().map(|&b| b as char).collect())
    }
}

pub fn push_utf16(s: &mut String, unit: u16) {
    if (0xD800..0xDC00).contains(&unit) {
        // High surrogate: store raw; caller must pair it.
        s.push(char::REPLACEMENT_CHARACTER);
    } else {
        // char::from_u32 handles BMP and lone surrogates become replacement chars (lossy),
        // but lone low surrogates are malformed anyway.
        s.push(char::from_u32(unit as u32).unwrap_or(char::REPLACEMENT_CHARACTER));
    }
}

/// Reads a full slice into a String, preserving surrogate pairs.
pub fn decode_utf16(data: &[u16]) -> String {
    let mut s = String::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let unit = data[i];
        if (0xD800..0xDC00).contains(&unit) && i + 1 < data.len() && (0xDC00..0xE000).contains(&data[i + 1]) {
            let c = 0x10000 + ((unit as u32 - 0xD800) << 10) + (data[i + 1] as u32 - 0xDC00);
            s.push(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER));
            i += 2;
        } else {
            s.push(char::from_u32(unit as u32).unwrap_or(char::REPLACEMENT_CHARACTER));
            i += 1;
        }
    }
    s
}

/// Ported from brut.util.BinaryDataInputStream.readBytes for full-stream reads.
pub fn read_to_end<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut v = Vec::new();
    r.read_to_end(&mut v)?;
    Ok(v)
}
