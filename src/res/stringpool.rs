// ResStringPool ported from brut.androlib.res.data.ResStringPool.
use crate::cursor::Cursor;
use std::io;

fn io_err(e: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, e)
}

#[derive(Debug, Clone)]
pub struct Span {
    pub tag: String,
    pub first_char: i32,
    pub last_char: i32,
}

#[derive(Debug, Clone)]
pub enum Text {
    Raw(String),
    Styled(String, Vec<Span>),
}

impl Text {
    pub fn value(&self) -> &str {
        match self {
            Text::Raw(s) => s,
            Text::Styled(s, _) => s,
        }
    }
    pub fn is_styled(&self) -> bool {
        matches!(self, Text::Styled(..))
    }
}

pub struct StringPool {
    string_offsets: Vec<u32>,
    strings: Vec<u8>,
    style_offsets: Vec<u32>,
    styles: Vec<u32>,
    is_utf8: bool,
    decoded: std::cell::RefCell<Vec<Option<Option<String>>>>,
}

#[derive(Debug)]
pub struct PoolHeader {
    pub string_count: u32,
    pub style_count: u32,
    pub flags: u32,
    pub strings_offset: u32,
    pub styles_offset: u32,
}

pub const UTF8_FLAG: u32 = 0x00000100;

impl StringPool {
    /// Parses a string pool chunk. The cursor is positioned right after the 8-byte chunk
    /// header. Returns the pool; cursor is left at the chunk end.
    pub fn parse(c: &mut Cursor, chunk_start: u64, header_size: usize, chunk_size: usize) -> std::io::Result<StringPool> {
        let string_count = c.read_u32()?;
        let style_count = c.read_u32()?;
        let flags = c.read_u32()?;
        let strings_offset = c.read_u32()?;
        let styles_offset = c.read_u32()?;
        // Skip any unread header bytes (cursor sits 8 bytes past the chunk start,
        // plus 12 bytes of pool header = 20 consumed; header_size counts from the
        // chunk start, so at most header_size - 28 bytes remain).
        let header_read = 20; // pool header(12) + chunk header(8)
        if header_size > header_read + 8 {
            c.skip(header_size - header_read - 8).map_err(|e| io_err(e))?;
        }

        let string_offsets = read_int_array_safe(c, string_count as usize, chunk_start + strings_offset as u64)?;
        let style_offsets = read_int_array_safe(c, style_count as usize, chunk_start + styles_offset as u64)?;

        let mut size = chunk_size as i64 - strings_offset as i64;
        if style_count > 0 {
            size = styles_offset as i64 - strings_offset as i64;
        }
        if size < 0 {
            size = 0;
        }
        let strings = c.read_bytes_vec(size as usize)?;

        let styles = if styles_offset > 0 && style_count > 0 {
            let ssize = chunk_size as i64 - styles_offset as i64;
            if ssize > 0 {
                let data = c.read_bytes_vec(ssize as usize)?;
                let mut v = Vec::with_capacity(data.len() / 4);
                let mut cc = Cursor::new(&data);
                while cc.available() >= 4 {
                    v.push(cc.read_u32()?);
                }
                v
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let is_utf8 = (flags & UTF8_FLAG) != 0;
        Ok(StringPool {
            string_offsets,
            strings,
            style_offsets,
            styles,
            is_utf8,
            decoded: std::cell::RefCell::new(Vec::new()),
        })
    }

    pub fn get_string(&self, index: i64) -> Option<String> {
        if index < 0 || index as usize >= self.string_offsets.len() || self.strings.is_empty() {
            return None;
        }
        let index = index as usize;
        {
            let d = self.decoded.borrow();
            if d.len() > index {
                if let Some(cached) = &d[index] {
                    return cached.clone();
                }
            }
        }
        let mut offset = self.string_offsets[index] as usize;
        let length;
        if self.is_utf8 {
            let (o, l) = get_utf8(&self.strings, offset);
            offset = o;
            length = l;
        } else {
            let (o, l) = get_utf16(&self.strings, offset);
            offset = o;
            length = l;
        }
        let string = self.decode_string(offset, length);
        {
            let mut d = self.decoded.borrow_mut();
            if d.is_empty() {
                d.resize(self.string_offsets.len(), None);
            }
            d[index] = Some(string.clone());
        }
        string
    }

    fn decode_string(&self, offset: usize, length: usize) -> Option<String> {
        if offset + length > self.strings.len() {
            return None;
        }
        if !self.is_utf8 {
            let data = &self.strings[offset..offset + length];
            let mut units = Vec::with_capacity(length / 2);
            let mut cc = Cursor::new(data);
            while cc.available() >= 2 {
                if let Ok(u) = cc.read_u16() {
                    units.push(u);
                } else {
                    break;
                }
            }
            return Some(crate::cursor::decode_utf16(&units));
        }
        let data = &self.strings[offset..offset + length];
        match std::str::from_utf8(data) {
            Ok(s) => Some(s.to_string()),
            Err(_) => {
                // CESU-8 fallback: decode surrogate pairs manually.
                Some(decode_cesu8(data))
            }
        }
    }

    pub fn get_text(&self, index: i64) -> Option<Text> {
        let string = self.get_string(index)?;
        let style = self.get_style(index);
        match style {
            None => Some(Text::Raw(string)),
            Some(spans) => {
                let len = string.chars().count() as i32;
                let mut out = Vec::new();
                for s in spans {
                    // Ignore the style if it's not in range.
                    if s.1 < 0 || s.1 > len || s.2 > len {
                        continue;
                    }
                    out.push(Span { tag: s.0, first_char: s.1, last_char: s.2 });
                }
                Some(Text::Styled(string, out))
            }
        }
    }

    fn get_style(&self, index: i64) -> Option<Vec<(String, i32, i32)>> {
        if index < 0 || index as usize >= self.style_offsets.len() || self.styles.is_empty() {
            return None;
        }
        let offset = (self.style_offsets[index as usize] / 4) as usize;
        let mut count = 0;
        let mut i = offset;
        while i + 2 < self.styles.len() {
            if (self.styles[i] as i32) < 0 {
                break;
            }
            count += 1;
            i += 3;
        }
        if count == 0 {
            return None;
        }
        let mut out = Vec::new();
        for j in 0..count {
            let tag = self.get_string(self.styles[offset + j * 3] as i64)?;
            out.push((tag, self.styles[offset + j * 3 + 1] as i32, self.styles[offset + j * 3 + 2] as i32));
        }
        Some(out)
    }

    pub fn debug_state(&self) -> String {
        format!(
            "offsets[0..4]={:?} n_offsets={} strings_len={} is_utf8={} styles_len={}",
            &self.string_offsets.iter().take(4).collect::<Vec<_>>(),
            self.string_offsets.len(),
            self.strings.len(),
            self.is_utf8,
            self.styles.len()
        )
    }

    pub fn find_string(&self, s: &str) -> i64 {
        for i in 0..self.string_offsets.len() {
            if self.get_string(i as i64).as_deref() == Some(s) {
                return i as i64;
            }
        }
        -1
    }
}

fn read_int_array_safe(c: &mut Cursor, len: usize, max_position: u64) -> std::io::Result<Vec<u32>> {
    let mut arr = Vec::with_capacity(len);
    for _ in 0..len {
        if c.position() >= max_position {
            break;
        }
        arr.push(c.read_u32()?);
    }
    Ok(arr)
}

/// Returns (offset after length bytes, length in bytes).
fn get_utf8(array: &[u8], offset: usize) -> (usize, usize) {
    let mut offset = offset;
    if offset >= array.len() {
        return (offset, 0);
    }
    let val = array[offset];
    if (val & 0x80) != 0 {
        offset += 2;
    } else {
        offset += 1;
    }
    if offset >= array.len() {
        return (offset, 0);
    }
    let val = array[offset];
    offset += 1;
    let length;
    if (val & 0x80) != 0 {
        if offset >= array.len() {
            return (offset, 0);
        }
        let low = array[offset] as usize;
        length = (((val & 0x7F) as usize) << 8) + low;
        offset += 1;
    } else {
        length = val as usize;
    }
    (offset, length)
}

/// Returns (offset after length bytes, length in bytes).
fn get_utf16(array: &[u8], offset: usize) -> (usize, usize) {
    if offset + 2 > array.len() {
        return (offset, 0);
    }
    let val = ((array[offset + 1] as u16) << 8) | array[offset] as u16;
    if (val & 0x8000) != 0 {
        if offset + 4 > array.len() {
            return (offset, 0);
        }
        let high = (array[offset + 3] as u32) << 8;
        let low = array[offset + 2] as u32;
        let len_value = (((val & 0x7FFF) as u32) << 16) + high + low;
        (offset + 4, (len_value * 2) as usize)
    } else {
        (offset + 2, (val as usize) * 2)
    }
}

fn decode_cesu8(data: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if b < 0x80 {
            s.push(b as char);
            i += 1;
        } else if (0xC0..0xE0).contains(&b) && i + 1 < data.len() {
            let c = ((b & 0x1F) as u32) << 6 | (data[i + 1] & 0x3F) as u32;
            s.push(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER));
            i += 2;
        } else if (0xE0..0xF0).contains(&b) && i + 2 < data.len() {
            // Check for a surrogate pair encoded as two 3-byte sequences.
            let unit = ((b & 0x0F) as u32) << 12
                | ((data[i + 1] & 0x3F) as u32) << 6
                | (data[i + 2] & 0x3F) as u32;
            if (0xD800..0xDC00).contains(&unit)
                && i + 5 < data.len()
                && data[i + 3] == 0xED
            {
                let low = ((data[i + 3] & 0x0F) as u32) << 12
                    | ((data[i + 4] & 0x3F) as u32) << 6
                    | (data[i + 5] & 0x3F) as u32;
                if (0xDC00..0xE000).contains(&low) {
                    let c = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                    s.push(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER));
                    i += 6;
                    continue;
                }
            }
            s.push(char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER));
            i += 3;
        } else {
            s.push(char::REPLACEMENT_CHARACTER);
            i += 1;
        }
    }
    s
}
