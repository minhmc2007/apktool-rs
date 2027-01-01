use apktool_rs::zip::ZipFile;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::Write;

fn put_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn put_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn empty_zip() -> Vec<u8> {
    let mut v = Vec::new();
    put_u32(&mut v, 0x06054b50);
    v.extend_from_slice(&[0u8; 16]);
    put_u16(&mut v, 0);
    v
}

fn single_entry_zip(
    name: &str,
    method: u16,
    payload: &[u8],
    uncomp_size: u32,
    extra: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    put_u32(&mut out, 0x04034b50);
    put_u16(&mut out, 20);
    put_u16(&mut out, 0);
    put_u16(&mut out, method);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0x21);
    put_u32(&mut out, 0);
    put_u32(&mut out, payload.len() as u32);
    put_u32(&mut out, uncomp_size);
    put_u16(&mut out, name.len() as u16);
    put_u16(&mut out, 0);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(payload);
    let cd_offset = out.len() as u32;
    let mut cd = Vec::new();
    put_u32(&mut cd, 0x02014b50);
    put_u16(&mut cd, 20);
    put_u16(&mut cd, 20);
    put_u16(&mut cd, 0);
    put_u16(&mut cd, method);
    put_u16(&mut cd, 0);
    put_u16(&mut cd, 0x21);
    put_u32(&mut cd, 0);
    put_u32(&mut cd, payload.len() as u32);
    put_u32(&mut cd, uncomp_size);
    put_u16(&mut cd, name.len() as u16);
    put_u16(&mut cd, extra.len() as u16);
    put_u16(&mut cd, 0);
    put_u16(&mut cd, 0);
    put_u16(&mut cd, 0);
    put_u32(&mut cd, 0);
    put_u32(&mut cd, 0);
    cd.extend_from_slice(name.as_bytes());
    cd.extend_from_slice(extra);
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    put_u32(&mut out, 0x06054b50);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0);
    put_u16(&mut out, 1);
    put_u16(&mut out, 1);
    put_u32(&mut out, cd_size);
    put_u32(&mut out, cd_offset);
    put_u16(&mut out, 0);
    out
}

#[test]
fn rejects_tiny_and_malformed_zip() {
    for len in 0..22 {
        assert!(ZipFile::from_bytes(vec![0u8; len]).is_err());
    }
    assert!(ZipFile::from_bytes(b"PK\x05\x06".to_vec()).is_err());
    let mut bad_cd = empty_zip();
    bad_cd[10..12].copy_from_slice(&1u16.to_le_bytes());
    assert!(ZipFile::from_bytes(bad_cd).is_err());
    let mut huge_offset = empty_zip();
    huge_offset[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(ZipFile::from_bytes(huge_offset).is_err());
}

#[test]
fn parses_empty_and_zip64_eocd() {
    let zip = ZipFile::from_bytes(empty_zip()).unwrap();
    assert!(zip.entries.is_empty());

    let mut v = Vec::new();
    v.extend_from_slice(&0x06064b50u32.to_le_bytes());
    v.extend_from_slice(&44u64.to_le_bytes());
    v.extend_from_slice(&45u16.to_le_bytes());
    v.extend_from_slice(&45u16.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&0u64.to_le_bytes());
    v.extend_from_slice(&0u64.to_le_bytes());
    v.extend_from_slice(&0u64.to_le_bytes());
    v.extend_from_slice(&0u64.to_le_bytes());
    v.extend_from_slice(&0x07064b50u32.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&0u64.to_le_bytes());
    v.extend_from_slice(&1u32.to_le_bytes());
    v.extend_from_slice(&0x06054b50u32.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&0xFFFFu16.to_le_bytes());
    v.extend_from_slice(&0xFFFFu16.to_le_bytes());
    v.extend_from_slice(&0xFFFFFFFFu32.to_le_bytes());
    v.extend_from_slice(&0xFFFFFFFFu32.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    let zip = ZipFile::from_bytes(v).unwrap();
    assert!(zip.entries.is_empty());
}

#[test]
fn rejects_trailing_bytes_after_eocd() {
    let mut zip = empty_zip();
    zip.push(0);
    assert!(ZipFile::from_bytes(zip).is_err());
}

#[test]
fn rejects_truncated_zip64_extra() {
    let extra = [1, 0, 4, 0, 1, 2, 3, 4];
    let zip = single_entry_zip("a", 0, b"x", 0xFFFFFFFF, &extra);
    assert!(ZipFile::from_bytes(zip).is_err());
}

#[test]
fn rejects_size_mismatch() {
    let stored = single_entry_zip("a", 0, b"hello", 4, &[]);
    let zip = ZipFile::from_bytes(stored).unwrap();
    assert!(zip.read("a").is_err());

    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(b"hello").unwrap();
    let compressed = enc.finish().unwrap();
    let deflated = single_entry_zip("a", 8, &compressed, 4, &[]);
    let zip = ZipFile::from_bytes(deflated).unwrap();
    assert!(zip.read("a").is_err());
}
