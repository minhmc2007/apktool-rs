use apktool_rs::zip::ZipFile;

fn empty_zip() -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&0x06054b50u32.to_le_bytes());
    v.extend_from_slice(&[0u8; 16]);
    v.extend_from_slice(&0u16.to_le_bytes());
    v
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
