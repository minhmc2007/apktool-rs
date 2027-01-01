use crate::res::arsc::{ChunkParser, RES_TABLE_TYPE};
use crate::res::axml::{RES_XML_RESOURCE_MAP_TYPE, RES_XML_START_ELEMENT_TYPE};
pub fn scan_refs(data: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut parser = ChunkParser::new(data, data.len() as u64);
    while parser.next() {
        match parser.chunk_type() {
            RES_XML_RESOURCE_MAP_TYPE => {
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
            RES_TABLE_TYPE => break,
            RES_XML_START_ELEMENT_TYPE => {
                let c = parser.stream();
                let _ = c.skip(8);
                let _ = c.read_i32();
                let _ = c.read_i32();
                let attribute_start = c.read_u16().unwrap_or(0) as u64;
                let attribute_size = c.read_u16().unwrap_or(20) as usize;
                let attribute_count = c.read_u16().unwrap_or(0) as usize;
                let start_position = c.position().saturating_sub(16);
                c.jump_to(start_position + attribute_start);
                for _ in 0..attribute_count {
                    let attribute_pos = c.position();
                    let _ = c.read_i32();
                    let _ = c.read_i32();
                    let _ = c.read_i32();
                    let value_size = c.read_u16().unwrap_or(0) as usize;
                    if value_size >= 8 {
                        let _ = c.skip(1);
                        let vtype = c.read_u8().unwrap_or(0);
                        let vdata = c.read_i32().unwrap_or(0);
                        if matches!(vtype, 0x01 | 0x02 | 0x07 | 0x08) {
                            out.push(vdata as u32);
                        }
                    }
                    c.jump_to(attribute_pos.saturating_add(attribute_size as u64));
                }
                parser.skip_chunk();
            }
            _ => parser.skip_chunk(),
        }
    }
    out
}
