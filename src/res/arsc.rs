use crate::cursor::Cursor;
use crate::res::stringpool::StringPool;
use crate::fasthash::FastSet;
use crate::res::table::*;
use crate::res::values::*;
use std::collections::HashMap;
use std::sync::Arc;
pub const RES_NULL_TYPE: u16 = 0x0000;
pub const RES_STRING_POOL_TYPE: u16 = 0x0001;
pub const RES_TABLE_TYPE: u16 = 0x0002;
pub const RES_XML_TYPE: u16 = 0x0003;
pub const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
pub const RES_TABLE_TYPE_TYPE: u16 = 0x0201;
pub const RES_TABLE_TYPE_SPEC_TYPE: u16 = 0x0202;
pub const RES_TABLE_LIBRARY_TYPE: u16 = 0x0203;
pub const RES_TABLE_OVERLAYABLE_TYPE: u16 = 0x0204;
pub const RES_TABLE_OVERLAYABLE_POLICY_TYPE: u16 = 0x0205;
pub const RES_TABLE_STAGED_ALIAS_TYPE: u16 = 0x0206;
pub const RES_TABLE_FLAGGED_TYPE: u16 = 0x0207;
pub const RES_TABLE_FLAG_LIST_TYPE: u16 = 0x0208;
const NO_ENTRY: u32 = 0xFFFFFFFF;
const NO_ENTRY_OFFSET16: u32 = 0xFFFF;
const TYPE_FLAG_SPARSE: u32 = 0x01;
const TYPE_FLAG_OFFSET16: u32 = 0x02;
const ENTRY_FLAG_COMPLEX: u32 = 0x0001;
const ENTRY_FLAG_COMPACT: u32 = 0x0008;
pub struct ChunkParser<'a> {
    c: Cursor<'a>,
    limit: u64,
    chunk_start: u64,
    chunk_type: u16,
    header_size: usize,
    chunk_size: usize,
    has_chunk: bool,
}
impl<'a> ChunkParser<'a> {
    pub fn new(data: &'a [u8], limit: u64) -> ChunkParser<'a> {
        ChunkParser {
            c: Cursor::new(data),
            limit,
            chunk_start: 0,
            chunk_type: 0,
            header_size: 0,
            chunk_size: 0,
            has_chunk: false,
        }
    }
    pub fn stream(&mut self) -> &mut Cursor<'a> {
        &mut self.c
    }
    pub fn read_u8(&mut self) -> Result<u8, String> {
        self.c.read_u8().map_err(|e| e.to_string())
    }
    pub fn read_u16(&mut self) -> Result<u16, String> {
        self.c.read_u16().map_err(|e| e.to_string())
    }
    pub fn read_u32(&mut self) -> Result<u32, String> {
        self.c.read_u32().map_err(|e| e.to_string())
    }
    pub fn read_i32(&mut self) -> Result<i32, String> {
        self.c.read_i32().map_err(|e| e.to_string())
    }
    pub fn read_utf16(&mut self, chars: usize) -> Result<String, String> {
        self.c.read_utf16(chars).map_err(|e| e.to_string())
    }
    pub fn skip(&mut self, n: usize) -> Result<(), String> {
        self.c.skip(n)
    }
    pub fn jump_to(&mut self, pos: u64) {
        self.c.jump_to(pos)
    }
    pub fn position(&self) -> u64 {
        self.c.position()
    }
    pub fn chunk_start(&self) -> u64 {
        self.chunk_start
    }
    pub fn chunk_type(&self) -> u16 {
        self.chunk_type
    }
    pub fn chunk_size(&self) -> usize {
        self.chunk_size
    }
    pub fn header_size(&self) -> usize {
        self.header_size
    }
    pub fn chunk_end(&self) -> u64 {
        self.chunk_start + self.chunk_size as u64
    }
    pub fn data_size(&self) -> usize {
        self.chunk_size - self.header_size
    }
    pub fn has_chunk(&self) -> bool {
        self.has_chunk
    }
    pub fn next(&mut self) -> bool {
        if self.has_chunk {
            self.c.jump_to(self.chunk_end());
            self.has_chunk = false;
        }
        if self.c.position() >= self.limit || self.c.available() < 8 {
            return false;
        }
        self.chunk_start = self.c.position();
        let t = match self.c.read_u16() {
            Ok(v) => v,
            Err(_) => return false,
        };
        let hs = match self.c.read_u16() {
            Ok(v) => v as usize,
            Err(_) => return false,
        };
        let sz = match self.c.read_u32() {
            Ok(v) => v as usize,
            Err(_) => return false,
        };
        if hs < 8 || sz < hs {
            return false;
        }
        self.chunk_type = t;
        self.header_size = hs;
        self.chunk_size = sz;
        self.has_chunk = true;
        true
    }
    pub fn skip_chunk(&mut self) {
        if self.has_chunk {
            self.c.jump_to(self.chunk_end());
            self.has_chunk = false;
        }
    }
}
pub struct ArscFlags {
    pub sparse: bool,
    pub compact: bool,
}
pub struct ArscParser {
    pub table: ResTable,
    keep_broken: bool,
    allow_dummy_specs: bool,
    missing_entry_specs: Vec<u32>,
    invalid_configs: Vec<String>,
    has_sparse: bool,
    has_compact: bool,
    flag_map: Option<HashMap<u32, String>>,
}
impl ArscParser {
    pub fn new(keep_broken: bool, allow_dummy_specs: bool) -> ArscParser {
        ArscParser {
            table: ResTable::new(),
            keep_broken,
            allow_dummy_specs,
            missing_entry_specs: Vec::new(),
            invalid_configs: Vec::new(),
            has_sparse: false,
            has_compact: false,
            flag_map: None,
        }
    }
    pub fn parse(&mut self, data: &[u8]) -> Result<(), String> {
        self.missing_entry_specs.clear();
        self.invalid_configs.clear();
        let mut parser = ChunkParser::new(data, data.len() as u64);
        if !parser.next() {
            return Err("Input file is empty.".to_string());
        }
        if parser.chunk_type() != RES_TABLE_TYPE {
            return Err("Unexpected chunk (expected: RES_TABLE_TYPE)".to_string());
        }
        parser.stream().read_u32().map_err(|e| e.to_string())?;
        self.parse_table(&mut parser, data)?;
        Ok(())
    }
    pub fn flags(&self) -> Option<Vec<String>> {
        self.flag_map
            .as_ref()
            .map(|m| m.values().cloned().collect())
    }
    fn parse_table(&mut self, parser: &mut ChunkParser, data: &[u8]) -> Result<(), String> {
        self.skip_unread_header(parser);
        let mut value_pool: Option<StringPool> = None;
        let mut type_pool: Option<StringPool> = None;
        let mut key_pool: Option<StringPool> = None;
        let limit = parser.chunk_end();
        let mut sub = ChunkParser::new(data, limit);
        sub.stream().jump_to(parser.position());
        while sub.next() {
            match sub.chunk_type() {
                RES_STRING_POOL_TYPE => {
                    let cs = sub.chunk_start();
                    let hs = sub.header_size();
                    let sz = sub.chunk_size();
                    let pool =
                        StringPool::parse(sub.stream(), cs, hs, sz).map_err(|e| e.to_string())?;
                    if value_pool.is_none() {
                        value_pool = Some(pool);
                    } else if type_pool.is_none() {
                        type_pool = Some(pool);
                    } else if key_pool.is_none() {
                        key_pool = Some(pool);
                    } else {
                        sub.skip_chunk();
                    }
                }
                RES_TABLE_FLAG_LIST_TYPE => {
                    self.parse_flag_list(&mut sub, value_pool.as_ref())?;
                }
                RES_TABLE_PACKAGE_TYPE => {
                    let tp = type_pool.take();
                    let kp = key_pool.take();
                    self.parse_package(&mut sub, data, value_pool.as_ref(), tp, kp)?;
                }
                _ => {
                    sub.skip_chunk();
                }
            }
        }
        self.table.has_sparse = self.has_sparse;
        self.table.has_compact = self.has_compact;
        Ok(())
    }
    fn parse_flag_list(
        &mut self,
        parser: &mut ChunkParser,
        value_pool: Option<&StringPool>,
    ) -> Result<(), String> {
        let count = parser.data_size() / 4;
        if count == 0 {
            return Ok(());
        }
        if self.flag_map.is_some() {
            parser.skip_chunk();
            return Ok(());
        }
        let vp = value_pool.ok_or("Missing value string pool.")?;
        self.skip_unread_header(parser);
        let mut map = HashMap::new();
        for _ in 0..count {
            let idx = parser.read_u32()?;
            if let Some(name) = vp.get_str(idx as i64) {
                map.insert(idx, name.to_string());
            }
        }
        self.flag_map = Some(map);
        Ok(())
    }
    fn parse_package(
        &mut self,
        parser: &mut ChunkParser,
        data: &[u8],
        value_pool: Option<&StringPool>,
        type_pool: Option<StringPool>,
        key_pool: Option<StringPool>,
    ) -> Result<(), String> {
        let pkg_header_size = parser.header_size();
        let mut id = parser.read_u32()? as u8;
        if id == 0 {
            self.table.shared_library = true;
            id = 2;
        }
        let name = parser.read_utf16(128)?;
        parser.skip(16)?;
        let type_id_offset = if pkg_header_size >= 288 {
            parser.read_u32()? as i32
        } else {
            0
        };
        self.skip_unread_header(parser);
        let main_loaded = self.table.main_group.is_some();
        let group_index = if let Some(gi) = self.table.get_package_group_index(id) {
            let group = &mut self.table.package_groups[gi];
            let package_index = group.packages.len();
            group.packages.push(ResPackage::new(gi, package_index));
            (gi, package_index)
        } else {
            let gi = self
                .table
                .add_package_group(id, name.clone(), main_loaded)?;
            (gi, 0)
        };
        let limit = parser.chunk_end();
        let mut sub = ChunkParser::new(data, limit);
        sub.stream().jump_to(parser.position());
        let mut type_pool = type_pool;
        let mut value_pool_owned: Option<StringPool> = None;
        let mut key_pool = key_pool;
        let mut missing_specs: Vec<u32> = Vec::new();
        let mut missing_set: FastSet<u32> = FastSet::default();
        let mut invalid_configs: Vec<String> = Vec::new();
        let mut has_sparse = false;
        let mut has_compact = false;
        let mut spec_streak = 0usize;
        let mut multiple_type_specs = false;
        while sub.next() {
            if sub.chunk_type() != RES_TABLE_TYPE_SPEC_TYPE {
                spec_streak = 0;
            }
            match sub.chunk_type() {
                RES_STRING_POOL_TYPE => {
                    let cs = sub.chunk_start();
                    let hs = sub.header_size();
                    let sz = sub.chunk_size();
                    let pool =
                        StringPool::parse(sub.stream(), cs, hs, sz).map_err(|e| e.to_string())?;
                    if value_pool_owned.is_none() && value_pool.is_none() {
                        value_pool_owned = Some(pool);
                    } else if type_pool.is_none() {
                        type_pool = Some(pool);
                    } else if key_pool.is_none() {
                        key_pool = Some(pool);
                    } else {
                        sub.skip_chunk();
                    }
                }
                RES_TABLE_TYPE_SPEC_TYPE => {
                    spec_streak += 1;
                    if spec_streak >= 2 {
                        multiple_type_specs = true;
                    }
                    let tp = type_pool.as_ref().ok_or("Missing type string pool.")?;
                    let id = sub.read_u8()? as u8;
                    sub.skip(3)?;
                    let entry_count = sub.read_u32()? as usize;
                    self.skip_unread_header(&mut sub);
                    sub.skip(entry_count.saturating_mul(4))?;
                    let type_name = tp.get_string(id as i64 - 1).unwrap_or_default();
                    let (gi, pi) = group_index;
                    let group = &mut self.table.package_groups[gi];
                    let pkg = &mut group.packages[pi];
                    pkg.add_type_spec(id, &type_name)?;
                }
                RES_TABLE_TYPE_TYPE => {
                    let vp_ref: Option<&StringPool> = match (&value_pool, &value_pool_owned) {
                        (Some(v), _) => Some(*v),
                        (None, Some(o)) => Some(o),
                        (None, None) => None,
                    };
                    self.parse_type(
                        &mut sub,
                        group_index,
                        vp_ref,
                        type_pool.as_ref(),
                        key_pool.as_ref(),
                        type_id_offset,
                        &mut invalid_configs,
                        &mut missing_specs,
                        &mut missing_set,
                        &mut has_sparse,
                        &mut has_compact,
                        None,
                    )?;
                }
                RES_TABLE_FLAGGED_TYPE => {
                    let flag_name_index = sub.read_u32()?;
                    let negated = sub.read_u8()? != 0;
                    sub.skip(3)?;
                    self.skip_unread_header(&mut sub);
                    let flag_name = self
                        .flag_map
                        .as_ref()
                        .and_then(|m| m.get(&flag_name_index))
                        .cloned();
                    let Some(flag_name) = flag_name else {
                        sub.skip_chunk();
                        continue;
                    };
                    let flag: EntryFlag = (Arc::from(flag_name), negated);
                    let vp_ref: Option<&StringPool> = match (&value_pool, &value_pool_owned) {
                        (Some(v), _) => Some(*v),
                        (None, Some(o)) => Some(o),
                        (None, None) => None,
                    };
                    let inner_limit = sub.chunk_end();
                    let mut inner = ChunkParser::new(data, inner_limit);
                    inner.stream().jump_to(sub.position());
                    while inner.next() {
                        if inner.chunk_type() == RES_TABLE_TYPE_TYPE {
                            self.parse_type(
                                &mut inner,
                                group_index,
                                vp_ref,
                                type_pool.as_ref(),
                                key_pool.as_ref(),
                                type_id_offset,
                                &mut invalid_configs,
                                &mut missing_specs,
                                &mut missing_set,
                                &mut has_sparse,
                                &mut has_compact,
                                Some(flag.clone()),
                            )?;
                        } else {
                            inner.skip_chunk();
                        }
                    }
                }
                RES_TABLE_LIBRARY_TYPE => {
                    let count = sub.read_u32()? as usize;
                    self.skip_unread_header(&mut sub);
                    for _ in 0..count {
                        let package_id = sub.read_u32()? as u8;
                        let package_name = sub.read_utf16(128)?;
                        if package_id != 0 && !package_name.is_empty() {
                            self.table
                                .add_dynamic_ref_package(package_id, &package_name);
                        }
                    }
                }
                RES_TABLE_OVERLAYABLE_TYPE => {
                    self.parse_overlayable(&mut sub, data, group_index)?;
                }
                RES_TABLE_STAGED_ALIAS_TYPE => {
                    let count = sub.read_u32()? as usize;
                    self.skip_unread_header(&mut sub);
                    for _ in 0..count {
                        let staged = sub.read_u32()?;
                        let finalized = sub.read_u32()?;
                        if staged != 0 && finalized != 0 {
                            let (gi, pi) = group_index;
                            let group = &mut self.table.package_groups[gi];
                            let pkg = &mut group.packages[pi];
                            pkg.aliases.insert(staged, finalized);
                        }
                    }
                }
                _ => {
                    sub.skip_chunk();
                }
            }
        }
        if self.allow_dummy_specs {
            let (gi, pi) = group_index;
            let group = &mut self.table.package_groups[gi];
            let pkg = &mut group.packages[pi];
            let group_id = group.id;
            for &res_id in &missing_specs {
                if !missing_set.contains(&res_id) {
                    continue;
                }
                let type_id = type_of(res_id);
                let type_name = match pkg.type_specs.get(&type_id) {
                    Some(ts) => ts.name.clone(),
                    None => continue,
                };
                let value = if type_name == "id" {
                    ResValue::CustomId
                } else if type_name == "string" {
                    ResValue::Str {
                        text: crate::res::stringpool::Text::Raw(String::new()),
                    }
                } else if matches!(
                    type_name.as_str(),
                    "array" | "attr" | "^attr-private" | "plurals" | "style"
                ) {
                    match BagValue::parse(&type_name, group_id, 0, &[]) {
                        Some(b) => ResValue::Bag(b),
                        None => ResValue::Primitive {
                            vtype: TYPE_NULL,
                            data: DATA_NULL_UNDEFINED,
                        },
                    }
                } else {
                    ResValue::Primitive {
                        vtype: TYPE_NULL,
                        data: DATA_NULL_UNDEFINED,
                    }
                };
                let entry_id = entry_of(res_id);
                let name = format!("{}0x{:08x}", DUMMY_PREFIX, res_id);
                let _ = pkg.add_entry_spec(group_id, type_id, entry_id, &name);
                let _ = pkg.add_entry(group_id, type_id, entry_id, "", value);
            }
        }
        self.has_sparse |= has_sparse;
        self.has_compact |= has_compact;
        if multiple_type_specs {
            self.table.sparse_resources = true;
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn parse_type(
        &mut self,
        parser: &mut ChunkParser,
        group_index: (usize, usize),
        value_pool: Option<&StringPool>,
        type_pool: Option<&StringPool>,
        key_pool: Option<&StringPool>,
        type_id_offset: i32,
        invalid_configs: &mut Vec<String>,
        missing_specs: &mut Vec<u32>,
        missing_set: &mut FastSet<u32>,
        has_sparse: &mut bool,
        has_compact: &mut bool,
        flag: Option<EntryFlag>,
    ) -> Result<(), String> {
        let tp = type_pool.ok_or("Missing type string pool.")?;
        let kp = key_pool.ok_or("Missing key string pool")?;
        let c = parser.stream();
        let id = ((c.read_u8().map_err(|e| e.to_string())? as i32 - type_id_offset) & 0xFF) as u8;
        let flags = c.read_u8().map_err(|e| e.to_string())? as u32;
        c.skip(2).map_err(|e| e.to_string())?;
        let entry_count = c.read_u32().map_err(|e| e.to_string())? as usize;
        let entries_start = c.read_i32().map_err(|e| e.to_string())? as i64;
        let config = parse_config(c).map_err(|e| e.to_string())?;
        self.skip_unread_header(parser);
        let (gi, pi) = group_index;
        let group = &mut self.table.package_groups[gi];
        let group_id = group.id;
        let pkg = &mut group.packages[pi];
        if !pkg.type_specs.contains_key(&id) {
            let type_name = tp.get_string(id as i64 - 1).unwrap_or_default();
            pkg.add_type_spec(id, &type_name)?;
        }
        let type_name = match pkg.type_specs.get(&id) {
            Some(spec) => spec.name.clone(),
            None => return Err(format!("Missing type spec: typeId=0x{:02x}", id)),
        };
        let is_invalid = config.is_invalid || invalid_configs.contains(&config.qualifiers);
        if config.is_invalid {
            invalid_configs.push(config.qualifiers.clone());
        }
        let add_entries = !is_invalid || self.keep_broken;
        let is_offset16 = (flags & TYPE_FLAG_OFFSET16) != 0;
        let is_sparse = (flags & TYPE_FLAG_SPARSE) != 0;
        if is_sparse {
            *has_sparse = true;
        }
        let qualifiers: EntryQualifiers = Arc::from(config.qualifiers.as_str());
        let qualifier_id = pkg.intern_qualifier(&qualifiers);
        let flag_id = flag.as_ref().map(|f| pkg.intern_flag(f));
        if add_entries {
            pkg.add_type_shared(id, qualifiers.clone());
        }
        let mut packed: Vec<(i64, u32)> = Vec::with_capacity(entry_count.min(1024));
        for i in 0..entry_count {
            let (index, offset) = if is_sparse {
                let index = parser.read_u16()? as u32;
                let offset = parser.read_u16()? as u32 * 4;
                (index, offset)
            } else {
                let index = i as u32;
                if is_offset16 {
                    let offset = parser.read_u16()? as u32;
                    let offset = if offset == NO_ENTRY_OFFSET16 {
                        NO_ENTRY
                    } else {
                        offset * 4
                    };
                    (index, offset)
                } else {
                    let offset = parser.read_u32()?;
                    (index, offset)
                }
            };
            if offset == NO_ENTRY {
                if add_entries && !pkg.has_entry_spec(id, index, group_id) {
                    let res_id = res_id_of(group_id, id, index);
                    if missing_set.insert(res_id) {
                        missing_specs.push(res_id);
                    }
                }
                continue;
            }
            let packed_key = ((offset as i32 as i64) << 32) | (index as i64);
            packed.push((packed_key, index));
        }
        packed.sort_by_key(|&(key, _)| key);
        let chunk_start = parser.chunk_start() as i64;
        let chunk_end = parser.chunk_end() as i64;
        let mut i = 0usize;
        while i < packed.len() {
            let offset = (packed[i].0 >> 32) as i32 as i64;
            let mut group_end = i + 1;
            while group_end < packed.len() && (packed[group_end].0 >> 32) == (packed[i].0 >> 32) {
                group_end += 1;
            }
            let entry_start = chunk_start + entries_start + offset;
            if entry_start >= chunk_end {
                break;
            }
            parser.jump_to(entry_start as u64);
            let parsed = parse_entry(parser.stream(), value_pool, &type_name, group_id)?;
            let (key, mut value, is_compact) = match parsed {
                Some((key, value, is_compact)) => (key, value, is_compact),
                None => (0, None, false),
            };
            if is_compact {
                *has_compact = true;
            }
            if !add_entries {
                i = group_end;
                continue;
            }
            let base_res_id = ((group_id as u32) << 24) | ((id as u32) << 16);
            let aliases_empty = pkg.aliases.is_empty();
            for j in i..group_end {
                let index = packed[j].1;
                let raw_res_id = base_res_id | (index & 0xFFFF);
                let check_res_id = if aliases_empty {
                    raw_res_id
                } else {
                    pkg.resolve_alias(raw_res_id)
                };
                if value.is_none() {
                    if !pkg.entry_specs.contains_key(&check_res_id)
                        && missing_set.insert(raw_res_id)
                    {
                        missing_specs.push(raw_res_id);
                    }
                    continue;
                }
                let check_key = EntryKey {
                    res_id: check_res_id,
                    qualifiers: qualifier_id,
                    flag: flag_id,
                };
                if pkg.entries.contains_key(&check_key) {
                    continue;
                }
                if !pkg.entry_specs.contains_key(&check_res_id) {
                    let name = kp.get_str(key as i64).unwrap_or("");
                    pkg.add_entry_spec_resolved(check_res_id, &name)?;
                    missing_set.remove(&raw_res_id);
                }
                let entry_value = if j + 1 == group_end {
                    value.take().unwrap()
                } else {
                    value.as_ref().unwrap().clone()
                };
                pkg.entries.insert(
                    EntryKey {
                        res_id: raw_res_id,
                        qualifiers: qualifier_id,
                        flag: flag_id,
                    },
                    ResEntry {
                        res_id: raw_res_id,
                        type_id: type_of(raw_res_id),
                        id: entry_of(raw_res_id),
                        qualifier_id,
                        qualifiers: qualifiers.clone(),
                        value: entry_value,
                        flag: flag.clone(),
                    },
                );
            }
            i = group_end;
        }
        Ok(())
    }
    fn parse_overlayable(
        &mut self,
        parser: &mut ChunkParser,
        data: &[u8],
        group_index: (usize, usize),
    ) -> Result<(), String> {
        let name = parser.read_utf16(256)?;
        let actor = parser.read_utf16(256)?;
        self.skip_unread_header(parser);
        if name.is_empty() {
            return Ok(());
        }
        let (gi, pi) = group_index;
        let group = &mut self.table.package_groups[gi];
        let pkg = &mut group.packages[pi];
        let overlayable_index = match pkg.overlayable_names.get(&name) {
            Some(&idx) => idx,
            None => {
                pkg.overlayables.push(ResOverlayable {
                    name: name.clone(),
                    actor: actor.clone(),
                    policies: Vec::new(),
                });
                let idx = pkg.overlayables.len() - 1;
                pkg.overlayable_names.insert(name.clone(), idx);
                idx
            }
        };
        let limit = parser.chunk_end();
        let mut sub = ChunkParser::new(data, limit);
        sub.stream().jump_to(parser.position());
        let mut policies: Vec<(u32, Vec<u32>)> = Vec::new();
        while sub.next() {
            if sub.chunk_type() != RES_TABLE_OVERLAYABLE_POLICY_TYPE {
                sub.skip_chunk();
                continue;
            }
            let flags = sub.read_u32()?;
            let entry_count = sub.read_u32()? as usize;
            self.skip_unread_header(&mut sub);
            let mut entries = Vec::with_capacity(entry_count.min(1024));
            for _ in 0..entry_count {
                entries.push(sub.read_u32()?);
            }
            policies.push((flags, entries));
        }
        let group = &mut self.table.package_groups[gi];
        let pkg = &mut group.packages[pi];
        pkg.overlayables[overlayable_index].policies = policies;
        Ok(())
    }
    fn skip_unread_header(&self, parser: &mut ChunkParser) {
        let cs = parser.chunk_start();
        let pos = parser.position();
        let hs = parser.header_size();
        let bytes_read = (pos - cs) as usize;
        if hs > bytes_read {
            let skip = hs - bytes_read;
            let _ = parser.stream().skip(skip);
        }
    }
}
fn parse_config(c: &mut Cursor) -> Result<ResConfig, String> {
    let start = c.position();
    let size = c.read_u32().map_err(|_| "eof".to_string())?;
    if size < 8 {
        return Err("Config size < 8".to_string());
    }
    let mcc = c.read_u16().map_err(|_| "eof")? as u32;
    let mnc = c.read_u16().map_err(|_| "eof")? as u32;
    let mut language = String::new();
    let mut region = String::new();
    if size >= 12 {
        language = unpack_language_or_region(c.read_bytes(2).map_err(|_| "eof")?, b'a');
        region = unpack_language_or_region(c.read_bytes(2).map_err(|_| "eof")?, b'0');
    }
    let mut orientation = 0;
    let mut touchscreen = 0;
    if size >= 14 {
        orientation = c.read_u8().map_err(|_| "eof")? as u32;
        touchscreen = c.read_u8().map_err(|_| "eof")? as u32;
    }
    let mut density = 0;
    if size >= 16 {
        density = c.read_u16().map_err(|_| "eof")? as u32;
    }
    let mut keyboard = 0;
    let mut navigation = 0;
    let mut input_flags = 0;
    let mut grammatical_inflection = 0;
    if size >= 20 {
        keyboard = c.read_u8().map_err(|_| "eof")? as u32;
        navigation = c.read_u8().map_err(|_| "eof")? as u32;
        input_flags = c.read_u8().map_err(|_| "eof")? as u32;
        grammatical_inflection = c.read_u8().map_err(|_| "eof")? as u32;
    }
    let mut screen_width = 0;
    let mut screen_height = 0;
    let mut sdk_version = 0;
    let mut minor_version = 0;
    if size >= 28 {
        screen_width = c.read_u16().map_err(|_| "eof")? as u32;
        screen_height = c.read_u16().map_err(|_| "eof")? as u32;
        sdk_version = c.read_u16().map_err(|_| "eof")? as u32;
        minor_version = c.read_u16().map_err(|_| "eof")? as u32;
    }
    let mut screen_layout = 0;
    let mut ui_mode = 0;
    let mut smallest_screen_width_dp = 0;
    if size >= 32 {
        screen_layout = c.read_u8().map_err(|_| "eof")? as u32;
        ui_mode = c.read_u8().map_err(|_| "eof")? as u32;
        smallest_screen_width_dp = c.read_u16().map_err(|_| "eof")? as u32;
    }
    let mut screen_width_dp = 0;
    let mut screen_height_dp = 0;
    if size >= 36 {
        screen_width_dp = c.read_u16().map_err(|_| "eof")? as u32;
        screen_height_dp = c.read_u16().map_err(|_| "eof")? as u32;
    }
    let mut locale_script = String::new();
    let mut locale_variant = String::new();
    if size >= 48 {
        locale_script = c.read_ascii(4).map_err(|_| "eof")?;
        locale_variant = c.read_ascii(8).map_err(|_| "eof")?;
    }
    let mut screen_layout2 = 0;
    let mut color_mode = 0;
    if size >= 52 {
        screen_layout2 = c.read_u8().map_err(|_| "eof")? as u32;
        color_mode = c.read_u8().map_err(|_| "eof")? as u32;
        let _ = c.read_u16();
    }
    let bytes_read = (c.position() - start) as usize;
    let mut unknown: Option<Vec<u8>> = None;
    let exceeding = size as i64 - bytes_read as i64;
    if exceeding > 0 {
        let buf = c
            .read_bytes(exceeding as usize)
            .map_err(|_| "eof")?
            .to_vec();
        if buf.iter().any(|&b| b != 0) {
            unknown = Some(buf);
        }
    }
    let mut config = ResConfig {
        mcc,
        mnc,
        language,
        region,
        orientation,
        touchscreen,
        density,
        keyboard,
        navigation,
        input_flags,
        grammatical_inflection,
        screen_width,
        screen_height,
        sdk_version,
        minor_version,
        screen_layout,
        ui_mode,
        smallest_screen_width_dp,
        screen_width_dp,
        screen_height_dp,
        locale_script,
        locale_variant,
        screen_layout2,
        color_mode,
        unknown,
        qualifiers: String::new(),
        is_invalid: false,
    };
    let (q, invalid) = config.compute_qualifiers();
    config.qualifiers = q;
    config.is_invalid = invalid;
    Ok(config)
}
fn unpack_language_or_region(input: &[u8], base: u8) -> String {
    if input.is_empty() || input[0] == 0 {
        return String::new();
    }
    let bytes = if (input[0] & 0x80) != 0 && input.len() >= 2 {
        vec![
            base.wrapping_add(input[1] & 0x1F),
            base.wrapping_add((input[1] & 0xE0) >> 5)
                .wrapping_add((input[0] & 0x03) << 3),
            base.wrapping_add((input[0] & 0x7C) >> 2),
        ]
    } else {
        input.to_vec()
    };
    bytes.into_iter().map(char::from).collect()
}
fn parse_entry(
    c: &mut Cursor,
    value_pool: Option<&StringPool>,
    type_name: &str,
    group_id: u8,
) -> Result<Option<(u32, Option<ResValue>, bool)>, String> {
    let hdr = c.read_bytes(8).map_err(|e| e.to_string())?;
    let size = u16::from_le_bytes([hdr[0], hdr[1]]) as u32;
    let flags = u16::from_le_bytes([hdr[2], hdr[3]]) as u32;
    let key = i32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
    let is_complex = (flags & ENTRY_FLAG_COMPLEX) != 0;
    let is_compact = (flags & ENTRY_FLAG_COMPACT) != 0;
    if key == -1 && !is_compact {
        return Ok(None);
    }
    let value;
    let mut key = key as u32;
    if is_complex && !is_compact {
        value = parse_bag(c, value_pool, type_name, group_id)?;
    } else if is_compact {
        let vtype = ((flags >> 8) & 0xFF) as u8;
        value = parse_item_typed(value_pool, type_name, false, vtype, key as i32, group_id)?;
        key = size;
    } else {
        value = parse_item(c, value_pool, type_name, false, group_id)?;
    }
    Ok(Some((key, value, is_compact)))
}
fn parse_bag(
    c: &mut Cursor,
    value_pool: Option<&StringPool>,
    type_name: &str,
    group_id: u8,
) -> Result<Option<ResValue>, String> {
    let parent_id = c.read_u32().map_err(|e| e.to_string())?;
    let count = c.read_u32().map_err(|e| e.to_string())? as usize;
    if type_name == "id" {
        return Ok(Some(ResValue::CustomId));
    }
    let mut raw_items: Vec<(u32, ResValue)> = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        let name = c.read_u32().map_err(|e| e.to_string())?;
        let value = parse_item(c, value_pool, type_name, true, group_id)?;
        if let Some(v) = value {
            raw_items.push((name, v));
        }
    }
    match BagValue::parse(type_name, group_id, parent_id, &raw_items) {
        Some(b) => Ok(Some(ResValue::Bag(b))),
        None => Ok(None),
    }
}
fn parse_item(
    c: &mut Cursor,
    value_pool: Option<&StringPool>,
    type_name: &str,
    in_bag: bool,
    group_id: u8,
) -> Result<Option<ResValue>, String> {
    let size_b = c.read_bytes(2).map_err(|e| e.to_string())?;
    let size = u16::from_le_bytes([size_b[0], size_b[1]]) as u32;
    if size < 8 {
        return Ok(None);
    }
    let rest = c.read_bytes(6).map_err(|e| e.to_string())?;
    let vtype = rest[1];
    let data = i32::from_le_bytes([rest[2], rest[3], rest[4], rest[5]]);
    parse_item_typed(value_pool, type_name, in_bag, vtype, data, group_id)
}
fn parse_item_typed(
    value_pool: Option<&StringPool>,
    type_name: &str,
    in_bag: bool,
    vtype: u8,
    data: i32,
    group_id: u8,
) -> Result<Option<ResValue>, String> {
    if type_name == "id"
        && (data == 0 || (vtype != TYPE_REFERENCE && vtype != TYPE_DYNAMIC_REFERENCE))
    {
        return Ok(Some(ResValue::CustomId));
    }
    if vtype == TYPE_STRING {
        let pool = value_pool.ok_or("Missing value string pool.")?;
        let text = match pool.get_text(data as i64) {
            Some(t) => t,
            None => return Ok(None),
        };
        let is_plain_str = !text.is_styled() && !text.value().is_empty();
        if is_plain_str && !in_bag && type_name != "string" {
            return Ok(Some(ResValue::FileRef {
                path: text.value().to_string(),
            }));
        }
        return Ok(Some(ResValue::Str { text }));
    }
    Ok(ResValue::parse_item(group_id, vtype, data))
}
