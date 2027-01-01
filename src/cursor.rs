use std::io;
pub struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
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
        self.data.len().saturating_sub(self.pos)
    }
    pub fn jump_to(&mut self, pos: u64) {
        self.pos = usize::try_from(pos).unwrap_or(usize::MAX);
    }
    fn end_for(&self, len: usize) -> io::Result<usize> {
        match self.pos.checked_add(len) {
            Some(end) if end <= self.data.len() => Ok(end),
            _ => Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "read out of bounds",
            )),
        }
    }
    pub fn read_u16(&mut self) -> io::Result<u16> {
        let end = self.end_for(2)?;
        let v = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos = end;
        Ok(v)
    }
    pub fn read_u8(&mut self) -> io::Result<u8> {
        let end = self.end_for(1)?;
        let v = self.data[self.pos];
        self.pos = end;
        Ok(v)
    }
    pub fn read_i32(&mut self) -> io::Result<i32> {
        let end = self.end_for(4)?;
        let mut b = [0u8; 4];
        b.copy_from_slice(&self.data[self.pos..end]);
        self.pos = end;
        Ok(i32::from_le_bytes(b))
    }
    pub fn read_u32(&mut self) -> io::Result<u32> {
        self.read_i32().map(|v| v as u32)
    }
    pub fn read_bytes(&mut self, len: usize) -> io::Result<&'a [u8]> {
        let end = self.end_for(len)?;
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    pub fn read_bytes_vec(&mut self, len: usize) -> io::Result<Vec<u8>> {
        Ok(self.read_bytes(len)?.to_vec())
    }
    pub fn skip_io(&mut self, len: usize) -> io::Result<()> {
        let end = self.end_for(len)?;
        self.pos = end;
        Ok(())
    }
    pub fn skip(&mut self, len: usize) -> Result<(), String> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&end| end <= self.data.len())
            .ok_or_else(|| "read out of bounds".to_string())?;
        self.pos = end;
        Ok(())
    }
    pub fn read_utf16(&mut self, chars: usize) -> io::Result<String> {
        let mut units: Vec<u16> = Vec::with_capacity(chars);
        for _ in 0..chars {
            let unit = self.read_u16()?;
            if unit == 0 {
                self.skip_io((chars - units.len() - 1) * 2)?;
                break;
            }
            units.push(unit);
        }
        Ok(decode_utf16(&units))
    }
    pub fn read_ascii(&mut self, len: usize) -> io::Result<String> {
        let bytes = self.read_bytes(len)?;
        let n = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(bytes[..n].iter().map(|&b| b as char).collect())
    }
}
pub fn decode_utf16(data: &[u16]) -> String {
    let mut s = String::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let unit = data[i];
        if (0xD800..0xDC00).contains(&unit)
            && i + 1 < data.len()
            && (0xDC00..0xE000).contains(&data[i + 1])
        {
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
