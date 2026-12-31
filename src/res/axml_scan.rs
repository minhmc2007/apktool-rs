// AXML reference scanning: determines whether the framework table is required
// before decoding a binary XML document (mirrors apktool's lazy framework load).
use crate::cursor::Cursor;
use crate::res::arsc::ChunkParser;

/// Collects resource ids referenced by an AXML document:
/// - resource-map ids (attribute names),
/// - typed attribute values that are references.
pub fn scan_refs(data: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut parser = ChunkParser::new(data, data.len() as u64);
    while parser.next() {
        match parser.chunk_type() {
            crate::res::axml::RES_XML_RESOURCE_MAP_TYPE => {
                let ds = parser.data_size();
                let cs = parser.chunk_start();
                let pos = parser.position();
                let hs = parser.header_size();
                let bytes_read = (pos - cs) as usize;
                if hs > bytes_read {
                    let _ = parser.skip(hs - bytes_read);
                }
                for _ in 0..ds / 4 {
                    if let Ok(id) = parser.read_u32() {
                        out.push(id);
                    }
                }
            }
            crate::res::arsc::RES_TABLE_TYPE => break,
            _ => {
                if (crate::res::axml::RES_XML_FIRST_CHUNK_TYPE..=crate::res::axml::RES_XML_LAST_CHUNK_TYPE)
                    .contains(&parser.chunk_type())
                    && parser.chunk_type() == crate::res::axml::RES_XML_START_ELEMENT_TYPE
                {
                    let c = parser.stream();
                    let _ = c.skip(8); // line, comment
                    let _ns = c.read_i32();
                    let _name = c.read_i32();
                    let attribute_start = c.read_u16().unwrap_or(0) as u64;
                    let attribute_size = c.read_u16().unwrap_or(20) as usize;
                    let attribute_count = c.read_u16().unwrap_or(0) as usize;
                    let start_position = c.position() - 16;
                    c.jump_to(start_position + attribute_start);
                    for _ in 0..attribute_count {
                        let _ns_a = c.read_i32().unwrap_or(0);
                        let _name_a = c.read_i32().unwrap_or(0);
                        let _raw = c.read_i32().unwrap_or(0);
                        let value_size = c.read_u16().unwrap_or(0) as usize;
                        if value_size < 8 {
                            continue;
                        }
                        c.skip(1).unwrap_or(());
                        let vtype = c.read_u8().unwrap_or(0);
                        let vdata = c.read_i32().unwrap_or(0);
                        if matches!(vtype, 0x01 | 0x02 | 0x07 | 0x08) {
                            out.push(vdata as u32);
                        }
                        if attribute_size > 20 {
                            let _ = c.skip(attribute_size - 20);
                        }
                    }
                }
                parser.skip_chunk();
            }
        }
    }
    out
}

fn skip_unread(c: &mut Cursor, chunk_start: u64, header_size: usize) {
    let bytes_read = (c.position() - chunk_start) as usize;
    if header_size > bytes_read {
        let _ = c.skip(header_size - bytes_read);
    }
}
