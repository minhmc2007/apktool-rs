use crate::cursor::Cursor;
fn io_err(e: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, e)
}
#[derive(Debug)]
pub struct PoolHeader {
    pub string_count: u32,
    pub style_count: u32,
    pub flags: u32,
    pub strings_offset: u32,
    pub styles_offset: u32,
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
    strings_len: usize,
    style_offsets: Vec<u32>,
    styles: Vec<u32>,
    decoded: Vec<Option<String>>,
}
pub const UTF8_FLAG: u32 = 0x00000100;
impl StringPool {
    pub fn parse(
        c: &mut Cursor,
        chunk_start: u64,
        header_size: usize,
        chunk_size: usize,
    ) -> std::io::Result<StringPool> {
        let string_count = c.read_u32()?;
        let style_count = c.read_u32()?;
        let flags = c.read_u32()?;
        let strings_offset = c.read_u32()?;
        let styles_offset = c.read_u32()?;
        let header_read = 20;
        if header_size > header_read + 8 {
            c.skip(header_size - header_read - 8).map_err(io_err)?;
        }
        let string_offsets = read_int_array_safe(
            c,
            string_count as usize,
            chunk_start + strings_offset as u64,
        )?;
        let style_offsets =
            read_int_array_safe(c, style_count as usize, chunk_start + styles_offset as u64)?;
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
        let strings_len = strings.len();
        let mut decoded = Vec::with_capacity(string_offsets.len());
        if strings_len == 0 {
            decoded.resize(string_offsets.len(), None);
        } else {
            for &raw_offset in &string_offsets {
                let mut offset = raw_offset as usize;
                let length;
                if is_utf8 {
                    let (o, l) = get_utf8(&strings, offset);
                    offset = o;
                    length = l;
                } else {
                    let (o, l) = get_utf16(&strings, offset);
                    offset = o;
                    length = l;
                }
                decoded.push(decode_string(&strings, is_utf8, offset, length));
            }
        }
        Ok(StringPool {
            string_offsets,
            strings_len,
            style_offsets,
            styles,
            decoded,
        })
    }
    pub fn get_str(&self, index: i64) -> Option<&str> {
        if index < 0 || index as usize >= self.string_offsets.len() || self.strings_len == 0 {
            return None;
        }
        self.decoded
            .get(index as usize)
            .and_then(|entry| entry.as_deref())
    }
    pub fn get_string(&self, index: i64) -> Option<String> {
        self.get_str(index).map(str::to_string)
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
                    if s.1 < 0 || s.1 > s.2 || s.2 > len {
                        continue;
                    }
                    out.push(Span {
                        tag: s.0,
                        first_char: s.1,
                        last_char: s.2,
                    });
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
            out.push((
                tag,
                self.styles[offset + j * 3 + 1] as i32,
                self.styles[offset + j * 3 + 2] as i32,
            ));
        }
        Some(out)
    }
    pub fn find_string(&self, s: &str) -> i64 {
        for i in 0..self.string_offsets.len() {
            if self.get_str(i as i64) == Some(s) {
                return i as i64;
            }
        }
        -1
    }
}
fn decode_string(strings: &[u8], is_utf8: bool, offset: usize, length: usize) -> Option<String> {
    if offset + length > strings.len() {
        return None;
    }
    if !is_utf8 {
        let data = &strings[offset..offset + length];
        let units: Vec<u16> = data
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        return Some(crate::cursor::decode_utf16(&units));
    }
    let data = &strings[offset..offset + length];
    match std::str::from_utf8(data) {
        Ok(s) => Some(s.to_string()),
        Err(_) => Some(decode_cesu8(data)),
    }
}
fn read_int_array_safe(c: &mut Cursor, len: usize, max_position: u64) -> std::io::Result<Vec<u32>> {
    let mut arr = Vec::with_capacity(len.min(1024));
    for _ in 0..len {
        if c.position() >= max_position {
            break;
        }
        arr.push(c.read_u32()?);
    }
    Ok(arr)
}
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
            let unit = ((b & 0x0F) as u32) << 12
                | ((data[i + 1] & 0x3F) as u32) << 6
                | (data[i + 2] & 0x3F) as u32;
            if (0xD800..0xDC00).contains(&unit) && i + 5 < data.len() && data[i + 3] == 0xED {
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
