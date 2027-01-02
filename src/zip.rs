use crate::cursor::Cursor;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub comp_size: u64,
    pub uncomp_size: u64,
    pub local_offset: u64,
}
pub struct ZipFile {
    data: Vec<u8>,
    pub entries: Vec<ZipEntry>,
    index: HashMap<String, usize>,
}
impl ZipFile {
    pub fn open(path: &Path) -> io::Result<ZipFile> {
        let data = fs::read(path)?;
        Self::from_bytes(data)
    }
    pub fn from_bytes(data: Vec<u8>) -> io::Result<ZipFile> {
        let entries = parse_central_directory(&data)?;
        let index = entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.name.clone(), i))
            .collect();
        Ok(ZipFile {
            data,
            entries,
            index,
        })
    }
    pub fn contains(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }
    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let index = self.index.get(name).copied().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("zip entry not found: {}", name),
            )
        })?;
        self.read_entry(&self.entries[index])
    }
    pub fn read_entry(&self, entry: &ZipEntry) -> io::Result<Vec<u8>> {
        if entry.local_offset > self.data.len() as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "local header offset out of bounds",
            ));
        }
        let mut c = Cursor::new(&self.data);
        c.jump_to(entry.local_offset);
        let sig = c.read_u32()?;
        if sig != 0x04034b50 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad local header signature",
            ));
        }
        c.skip_io(22)?;
        let name_len = c.read_u16()? as usize;
        let extra_len = c.read_u16()? as usize;
        c.skip_io(name_len)?;
        c.skip_io(extra_len)?;
        let comp_len = usize::try_from(entry.comp_size).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "compressed size out of bounds")
        })?;
        let comp = c.read_bytes(comp_len)?;
        match entry.method {
            0 => {
                if comp.len() as u64 != entry.uncomp_size {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "stored entry size mismatch",
                    ));
                }
                Ok(comp.to_vec())
            }
            8 => {
                let mut out = Vec::new();
                let decoder = flate2::read::DeflateDecoder::new(comp);
                let mut limited = decoder.take(entry.uncomp_size.saturating_add(1));
                limited.read_to_end(&mut out)?;
                if out.len() as u64 != entry.uncomp_size {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "deflated entry size mismatch",
                    ));
                }
                Ok(out)
            }
            m => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unsupported zip method: {}", m),
            )),
        }
    }
    pub fn file_names(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        self.entries
            .iter()
            .filter(|e| !e.name.ends_with('/'))
            .map(|e| e.name.clone())
            .filter(|n| seen.insert(n.clone()))
            .collect()
    }
}
fn parse_central_directory(data: &[u8]) -> io::Result<Vec<ZipEntry>> {
    let eocd = find_eocd(data)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no EOCD in zip"))?;
    if eocd.cd_offset > data.len() as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "central directory offset out of bounds",
        ));
    }
    let mut entries = Vec::new();
    let mut c = Cursor::new(data);
    c.jump_to(eocd.cd_offset);
    for _ in 0..eocd.entry_count {
        if c.read_u32()? != 0x02014b50 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad central directory entry",
            ));
        }
        c.skip_io(4)?;
        c.skip_io(2)?;
        let method = c.read_u16()?;
        c.skip_io(8)?;
        let mut comp_size = c.read_u32()? as u64;
        let mut uncomp_size = c.read_u32()? as u64;
        let name_len = c.read_u16()? as usize;
        let extra_len = c.read_u16()? as usize;
        let comment_len = c.read_u16()? as usize;
        c.skip_io(8)?;
        let mut local_offset = c.read_u32()? as u64;
        let name = String::from_utf8_lossy(c.read_bytes(name_len)?).into_owned();
        let extra = c.read_bytes_vec(extra_len)?;
        c.skip_io(comment_len)?;
        let mut ec = Cursor::new(&extra);
        while ec.available() >= 4 {
            let id = ec.read_u16()?;
            let size = ec.read_u16()? as usize;
            if size > ec.available() {
                break;
            }
            if id == 0x0001 {
                let payload = ec.read_bytes(size)?;
                let mut zc = Cursor::new(payload);
                if uncomp_size == 0xFFFFFFFF {
                    uncomp_size = read_zip64_u64(&mut zc)?;
                }
                if comp_size == 0xFFFFFFFF {
                    comp_size = read_zip64_u64(&mut zc)?;
                }
                if local_offset == 0xFFFFFFFF {
                    local_offset = read_zip64_u64(&mut zc)?;
                }
            } else {
                ec.skip_io(size)?;
            }
        }
        entries.push(ZipEntry {
            name,
            method,
            comp_size,
            uncomp_size,
            local_offset,
        });
    }
    Ok(entries)
}
struct Eocd {
    entry_count: u64,
    cd_offset: u64,
}
fn read_zip64_u64(c: &mut Cursor) -> io::Result<u64> {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(c.read_bytes(8)?);
    Ok(u64::from_le_bytes(bytes))
}
fn find_eocd(data: &[u8]) -> Option<Eocd> {
    if data.len() < 22 {
        return None;
    }
    let min = data.len().saturating_sub(22 + 0xFFFF);
    let mut i = data.len() - 22;
    loop {
        let sig = u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
        if sig == 0x06054b50 {
            let comment_len = u16::from_le_bytes([data[i + 20], data[i + 21]]) as usize;
            if i + 22 + comment_len == data.len() {
                let mut c = Cursor::new(data);
                c.jump_to(i as u64 + 4);
                c.read_u16().ok()?;
                c.read_u16().ok()?;
                let entries_disk = c.read_u16().ok()? as u64;
                let entries_total = c.read_u16().ok()? as u64;
                let cd_size = c.read_u32().ok()? as u64;
                let cd_offset = c.read_u32().ok()? as u64;
                if entries_disk == 0xFFFF
                    || entries_total == 0xFFFF
                    || cd_size == 0xFFFFFFFF
                    || cd_offset == 0xFFFFFFFF
                {
                    return parse_zip64_eocd(data, i);
                }
                return Some(Eocd {
                    entry_count: entries_total,
                    cd_offset,
                });
            }
        }
        if i == min {
            return None;
        }
        i -= 1;
    }
}
fn parse_zip64_eocd(data: &[u8], eocd_off: usize) -> Option<Eocd> {
    if eocd_off < 20 {
        return None;
    }
    let loc = eocd_off - 20;
    let loc_sig = u32::from_le_bytes(data[loc..loc + 4].try_into().ok()?);
    if loc_sig != 0x07064b50 {
        return None;
    }
    let z_off = u64::from_le_bytes(data[loc + 8..loc + 16].try_into().ok()?);
    let end = z_off.checked_add(56)?;
    if end > data.len() as u64 {
        return None;
    }
    let z = usize::try_from(z_off).ok()?;
    if u32::from_le_bytes(data[z..z + 4].try_into().ok()?) != 0x06064b50 {
        return None;
    }
    let entry_count = u64::from_le_bytes(data[z + 32..z + 40].try_into().ok()?);
    let cd_offset = u64::from_le_bytes(data[z + 48..z + 56].try_into().ok()?);
    if cd_offset > data.len() as u64 {
        return None;
    }
    Some(Eocd {
        entry_count,
        cd_offset,
    })
}
pub struct ZipWriter {
    entries: Vec<(String, Vec<u8>, bool)>,
}
impl ZipWriter {
    pub fn new() -> ZipWriter {
        ZipWriter {
            entries: Vec::new(),
        }
    }
    pub fn add(&mut self, name: &str, data: Vec<u8>, compress: bool) {
        self.entries.push((name.to_string(), data, compress));
    }
    pub fn write_to(&self, path: &Path) -> io::Result<()> {
        let mut out = fs::File::create(path)?;
        let mut body = Vec::new();
        let mut cd = Vec::new();
        let mut offset: u32 = 0;
        for (name, data, compress) in &self.entries {
            let crc = crc32(data);
            let (method, payload): (u16, Vec<u8>) = if *compress && !data.is_empty() {
                let mut enc =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                enc.write_all(data)?;
                (8, enc.finish()?)
            } else {
                (0, data.clone())
            };
            let mut lh = Vec::new();
            put_u32(&mut lh, 0x04034b50);
            put_u16(&mut lh, 20);
            put_u16(&mut lh, 0);
            put_u16(&mut lh, method);
            put_u16(&mut lh, 0);
            put_u16(&mut lh, 0x21);
            put_u32(&mut lh, crc);
            put_u32(&mut lh, payload.len() as u32);
            put_u32(&mut lh, data.len() as u32);
            put_u16(&mut lh, name.len() as u16);
            put_u16(&mut lh, 0);
            body.write_all(&lh)?;
            body.write_all(name.as_bytes())?;
            body.write_all(&payload)?;
            put_u32(&mut cd, 0x02014b50);
            put_u16(&mut cd, 20);
            put_u16(&mut cd, 20);
            put_u16(&mut cd, 0);
            put_u16(&mut cd, method);
            put_u16(&mut cd, 0);
            put_u16(&mut cd, 0x21);
            put_u32(&mut cd, crc);
            put_u32(&mut cd, payload.len() as u32);
            put_u32(&mut cd, data.len() as u32);
            put_u16(&mut cd, name.len() as u16);
            put_u16(&mut cd, 0);
            put_u16(&mut cd, 0);
            put_u16(&mut cd, 0);
            put_u16(&mut cd, 0);
            put_u32(&mut cd, 0);
            put_u32(&mut cd, offset);
            cd.write_all(name.as_bytes())?;
            offset =
                (offset as u64 + lh.len() as u64 + name.len() as u64 + payload.len() as u64) as u32;
        }
        out.write_all(&body)?;
        let cd_offset = offset;
        out.write_all(&cd)?;
        let mut eocd = Vec::new();
        put_u32(&mut eocd, 0x06054b50);
        put_u16(&mut eocd, 0);
        put_u16(&mut eocd, 0);
        put_u16(&mut eocd, self.entries.len() as u16);
        put_u16(&mut eocd, self.entries.len() as u16);
        put_u32(&mut eocd, cd.len() as u32);
        put_u32(&mut eocd, cd_offset);
        put_u16(&mut eocd, 0);
        out.write_all(&eocd)?;
        Ok(())
    }
}
fn put_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn put_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFFFFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFFFFFF
}
