use crate::res::arsc::{ChunkParser, RES_STRING_POOL_TYPE, RES_XML_TYPE};
use crate::res::encoder::encode_attribute_value_typed;
use crate::res::serializer::ResXmlSerializer;
use crate::res::stringpool::StringPool;
use crate::res::table::{
    entry_of, pkg_of, type_of, ResTable, APP_PACKAGE_ID, DUMMY_PREFIX, SYS_PACKAGE_ID,
};
use crate::res::values::*;
pub const RES_XML_FIRST_CHUNK_TYPE: u16 = 0x0100;
pub const RES_XML_LAST_CHUNK_TYPE: u16 = 0x017F;
pub const RES_XML_START_NAMESPACE_TYPE: u16 = 0x0100;
pub const RES_XML_END_NAMESPACE_TYPE: u16 = 0x0101;
pub const RES_XML_START_ELEMENT_TYPE: u16 = 0x0102;
pub const RES_XML_END_ELEMENT_TYPE: u16 = 0x0103;
pub const RES_XML_CDATA_TYPE: u16 = 0x0104;
pub const RES_XML_RESOURCE_MAP_TYPE: u16 = 0x0180;
pub const ANDROID_RES_NS: &str = "http://schemas.android.com/apk/res/android";
pub const ANDROID_RES_NS_AUTO: &str = "http://schemas.android.com/apk/res-auto";
#[derive(Debug, Clone)]
struct Attribute {
    ns: i32,
    name: i32,
    raw_value: i32,
    value_type: u8,
    value_data: i32,
}
pub struct NamespaceStack {
    data: Vec<i32>,
    data_len: usize,
    depth: i32,
}
impl NamespaceStack {
    fn new() -> NamespaceStack {
        NamespaceStack {
            data: vec![0; 32],
            data_len: 0,
            depth: -1,
        }
    }
    fn reset(&mut self) {
        self.data_len = 0;
        self.depth = -1;
        self.increment_depth();
    }
    fn get_depth(&self) -> i32 {
        self.depth
    }
    fn increment_depth(&mut self) {
        self.ensure_capacity();
        let offset = self.data_len;
        self.data[offset] = 0;
        self.data[offset + 1] = 0;
        self.data_len += 2;
        self.depth += 1;
    }
    fn ensure_capacity(&mut self) {
        if self.data.len() - self.data_len >= 2 {
            return;
        }
        self.data.resize(self.data.len() + 32, 0);
    }
    fn decrement_depth(&mut self) {
        if self.data_len == 0 {
            return;
        }
        let offset = self.data_len - 1;
        let count = self.data[offset];
        self.data_len -= (2 + count as usize * 2).min(self.data_len);
        self.depth -= 1;
    }
    fn get_count(&self, depth: i32) -> i32 {
        if self.data_len == 0 || depth <= 0 {
            return 0;
        }
        let mut depth = depth;
        if depth > self.depth {
            depth = self.depth;
        }
        let mut total = 0;
        let mut offset = 0usize;
        while depth > 0 {
            let count = self.data[offset];
            total += count;
            offset += (2 + count as usize * 2).min(self.data_len - offset);
            depth -= 1;
        }
        total
    }
    fn get_current_count(&self) -> i32 {
        if self.data_len == 0 {
            return 0;
        }
        self.data[self.data_len - 1]
    }
    fn push(&mut self, prefix: i32, uri: i32) {
        self.ensure_capacity();
        let offset = self.data_len - 1;
        let count = self.data[offset];
        self.data[offset - 1 - count as usize * 2] = count + 1;
        self.data[offset] = prefix;
        self.data[offset + 1] = uri;
        self.data[offset + 2] = count + 1;
        self.data_len += 2;
    }
    fn pop(&mut self) -> bool {
        if self.data_len == 0 {
            return false;
        }
        let offset = self.data_len - 1;
        let mut count = self.data[offset];
        if count == 0 {
            return false;
        }
        count -= 1;
        let mut offset = offset - 2;
        self.data[offset] = count;
        offset -= (1 + count as usize * 2).min(offset + 1);
        self.data[offset] = count;
        self.data_len -= 2;
        true
    }
    fn get(&self, index: i32, is_prefix: bool) -> i32 {
        if self.data_len == 0 || index < 0 {
            return -1;
        }
        let mut index = index;
        let mut offset = 0usize;
        let mut i = self.depth;
        while i >= 0 {
            let count = self.data[offset];
            if index >= count {
                index -= count;
                offset += (2 + count as usize * 2).min(self.data_len - offset);
                i -= 1;
                continue;
            }
            offset += 1 + index as usize * 2;
            if !is_prefix {
                offset += 1;
            }
            if offset >= self.data_len {
                return -1;
            }
            return self.data[offset];
        }
        -1
    }
    fn get_prefix(&self, index: i32) -> i32 {
        self.get(index, true)
    }
    fn get_uri(&self, index: i32) -> i32 {
        self.get(index, false)
    }
}
pub trait EventHandler {
    fn on_start_tag(
        &mut self,
        _depth: usize,
        _name: &str,
        _attrs: &[(String, String, String)],
    ) -> bool {
        false
    }
    fn on_attribute(
        &mut self,
        _depth: usize,
        _tag: &str,
        _ns: &str,
        _name: &str,
        _value: &str,
    ) -> bool {
        false
    }
    fn on_end_tag(&mut self, _depth: usize, _name: &str) -> bool {
        false
    }
}
enum TableAccess<'a> {
    Mutable(&'a mut ResTable),
    ReadOnly(&'a ResTable),
}
impl TableAccess<'_> {
    fn get(&self) -> &ResTable {
        match self {
            TableAccess::Mutable(table) => table,
            TableAccess::ReadOnly(table) => table,
        }
    }
    fn as_mut(&mut self) -> Option<&mut ResTable> {
        match self {
            TableAccess::Mutable(table) => Some(*table),
            TableAccess::ReadOnly(_) => None,
        }
    }
}
pub struct AxmlDecoder<'a> {
    table: TableAccess<'a>,
    ignore_raw_values: bool,
    skip_unresolved: bool,
    pending_mutations: Vec<(u32, u8)>,
    mutation_conflict: bool,
    spec_conflict: bool,
}
pub struct AxmlResult {
    pub has_raw_values: bool,
}
impl<'a> AxmlDecoder<'a> {
    pub fn new(
        table: &'a mut ResTable,
        ignore_raw_values: bool,
        skip_unresolved: bool,
    ) -> AxmlDecoder<'a> {
        AxmlDecoder {
            table: TableAccess::Mutable(table),
            ignore_raw_values,
            skip_unresolved,
            pending_mutations: Vec::new(),
            mutation_conflict: false,
            spec_conflict: false,
        }
    }
    pub fn new_readonly(
        table: &'a ResTable,
        ignore_raw_values: bool,
        skip_unresolved: bool,
    ) -> AxmlDecoder<'a> {
        AxmlDecoder {
            table: TableAccess::ReadOnly(table),
            ignore_raw_values,
            skip_unresolved,
            pending_mutations: Vec::new(),
            mutation_conflict: false,
            spec_conflict: false,
        }
    }
    pub fn take_pending_mutations(&mut self) -> Vec<(u32, u8)> {
        std::mem::take(&mut self.pending_mutations)
    }
    pub fn has_conflict(&self) -> bool {
        self.mutation_conflict || self.spec_conflict
    }
    pub fn decode(
        &mut self,
        data: &[u8],
        serial: &mut ResXmlSerializer,
        mut handler: Option<&mut dyn EventHandler>,
    ) -> Result<AxmlResult, String> {
        let mut pool: Option<StringPool> = None;
        let mut resource_map: Vec<u32> = Vec::new();
        let mut has_raw_values = false;
        let mut ns = NamespaceStack::new();
        ns.reset();
        serial.set_output();
        serial.start_document();
        let mut top = ChunkParser::new(data, data.len() as u64);
        if !top.next() {
            return Err("Input file is empty.".to_string());
        }
        if top.chunk_type() != RES_XML_TYPE {
            return Err("Unexpected chunk (expected: RES_XML_TYPE)".to_string());
        }
        let inner_limit = top.chunk_end();
        let inner_start = top.position();
        let mut parser = ChunkParser::new(data, inner_limit);
        parser.stream().jump_to(inner_start);
        let mut last_event_end = false;
        let mut pending_decrement = false;
        let mut element_depth = 0usize;
        'outer: loop {
            if pending_decrement {
                ns.decrement_depth();
                pending_decrement = false;
            }
            if parser.has_chunk() {
                parser.skip_chunk();
            }
            if last_event_end && ns.get_depth() == 0 && ns.get_current_count() == 0 {
                break 'outer;
            }
            loop {
                if !parser.next() {
                    break 'outer;
                }
                if parser.chunk_type() == crate::res::arsc::RES_NULL_TYPE {
                    parser.skip_chunk();
                    continue;
                }
                break;
            }
            let chunk_type = parser.chunk_type();
            match chunk_type {
                RES_STRING_POOL_TYPE => {
                    let cs = parser.chunk_start();
                    let hs = parser.header_size();
                    let sz = parser.chunk_size();
                    pool = Some(
                        StringPool::parse(parser.stream(), cs, hs, sz)
                            .map_err(|e| e.to_string())?,
                    );
                    continue;
                }
                RES_XML_RESOURCE_MAP_TYPE => {
                    let ds = parser.data_size();
                    self.skip_unread_header(&mut parser);
                    resource_map.clear();
                    for _ in 0..ds / 4 {
                        resource_map.push(parser.read_u32()?);
                    }
                    continue;
                }
                _ => {}
            }
            if !(RES_XML_FIRST_CHUNK_TYPE..=RES_XML_LAST_CHUNK_TYPE).contains(&chunk_type) {
                parser.skip_chunk();
                continue;
            }
            let c = parser.stream();
            c.skip(8).map_err(|e| e.to_string())?;
            match chunk_type {
                RES_XML_START_NAMESPACE_TYPE => {
                    let prefix = parser.read_i32()?;
                    let uri = parser.read_i32()?;
                    self.skip_unread_header(&mut parser);
                    ns.push(prefix, uri);
                }
                RES_XML_END_NAMESPACE_TYPE => {
                    parser.skip(8)?;
                    self.skip_unread_header(&mut parser);
                    ns.pop();
                }
                RES_XML_START_ELEMENT_TYPE => {
                    let start_position = parser.position();
                    let namespace_index = parser.read_i32()?;
                    let name_index = parser.read_i32()?;
                    let attribute_start = parser.read_u16()? as u64;
                    let attribute_size = parser.read_u16()? as usize;
                    let attribute_count = parser.read_u16()? as usize;
                    let _id_index = parser.read_u16()?;
                    let _class_index = parser.read_u16()?;
                    let _style_index = parser.read_u16()?;
                    self.skip_unread_header(&mut parser);
                    parser.jump_to(start_position + attribute_start);
                    let mut attributes: Vec<Attribute> = Vec::with_capacity(attribute_count);
                    for _ in 0..attribute_count {
                        let ns_a = parser.read_i32()?;
                        let name_a = parser.read_i32()?;
                        let raw_a = parser.read_i32()?;
                        let value_size = parser.read_u16()? as usize;
                        if value_size < 8 {
                            continue;
                        }
                        parser.skip(1)?;
                        let vtype = parser.read_u8()?;
                        let vdata = parser.read_i32()?;
                        if attribute_size > 20 {
                            parser.skip(attribute_size - 20)?;
                        }
                        let attr = Attribute {
                            ns: ns_a,
                            name: name_a,
                            raw_value: raw_a,
                            value_type: vtype,
                            value_data: vdata,
                        };
                        if attr.value_type == TYPE_STRING {
                            if attr.value_data != attr.raw_value {
                                has_raw_values = true;
                            }
                        } else if attr.raw_value >= 0 {
                            has_raw_values = true;
                        }
                        attributes.push(attr);
                    }
                    ns.increment_depth();
                    element_depth += 1;
                    let name = pool
                        .as_ref()
                        .and_then(|p| p.get_str(name_index as i64))
                        .unwrap_or("");
                    let elem_ns = pool
                        .as_ref()
                        .and_then(|p| p.get_str(namespace_index as i64))
                        .unwrap_or("");
                    let mut handler_attrs: Vec<(String, String, String)> = Vec::new();
                    for i in 0..attributes.len() {
                        let (a_ns, a_name, a_val) = self.render_attribute(
                            i,
                            &attributes,
                            &pool,
                            &resource_map,
                            has_raw_values,
                        );
                        handler_attrs.push((a_ns, a_name, a_val));
                    }
                    let mut handler_skip = false;
                    if let Some(h) = handler.as_deref_mut() {
                        handler_skip = h.on_start_tag(element_depth, name, &handler_attrs);
                    }
                    if !handler_skip {
                        let ns_start = ns.get_count(ns.get_depth() - 1);
                        let ns_end = ns.get_count(ns.get_depth());
                        for i in ns_start..ns_end {
                            let prefix_idx = ns.get_prefix(i);
                            let uri_idx = ns.get_uri(i);
                            let prefix = pool
                                .as_ref()
                                .and_then(|p| p.get_str(prefix_idx as i64))
                                .unwrap_or("");
                            let uri = pool
                                .as_ref()
                                .and_then(|p| p.get_str(uri_idx as i64))
                                .unwrap_or("");
                            serial.set_prefix(prefix, uri);
                        }
                        let elem_ns_opt = if elem_ns.is_empty() {
                            None
                        } else {
                            Some(elem_ns)
                        };
                        serial.start_tag(elem_ns_opt, name);
                        for (a_ns, a_name, a_val) in &handler_attrs {
                            let suppressed = handler.as_deref_mut().map_or(false, |h| {
                                h.on_attribute(element_depth, name, a_ns, a_name, a_val)
                            });
                            if suppressed {
                                continue;
                            }
                            let a_ns_opt = if a_ns.is_empty() {
                                None
                            } else {
                                Some(a_ns.as_str())
                            };
                            serial.attribute(a_ns_opt, a_name, a_val);
                        }
                    }
                }
                RES_XML_END_ELEMENT_TYPE => {
                    let namespace_index = parser.read_i32()?;
                    let name_index = parser.read_i32()?;
                    self.skip_unread_header(&mut parser);
                    let name = pool
                        .as_ref()
                        .and_then(|p| p.get_str(name_index as i64))
                        .unwrap_or("");
                    let elem_ns = pool
                        .as_ref()
                        .and_then(|p| p.get_str(namespace_index as i64))
                        .unwrap_or("");
                    last_event_end = true;
                    let mut handler_skip = false;
                    if let Some(h) = handler.as_deref_mut() {
                        handler_skip = h.on_end_tag(element_depth, name);
                    }
                    if !handler_skip {
                        let elem_ns_opt = if elem_ns.is_empty() {
                            None
                        } else {
                            Some(elem_ns)
                        };
                        serial.end_tag(elem_ns_opt, name);
                    }
                    element_depth -= 1;
                    pending_decrement = true;
                }
                RES_XML_CDATA_TYPE => {
                    let name_index = parser.read_i32()?;
                    parser.skip(8)?;
                    self.skip_unread_header(&mut parser);
                    let text = pool
                        .as_ref()
                        .and_then(|p| p.get_str(name_index as i64))
                        .unwrap_or("");
                    serial.text(text);
                }
                _ => {
                    parser.skip_chunk();
                }
            }
        }
        serial.end_document();
        Ok(AxmlResult { has_raw_values })
    }
    fn skip_unread_header(&self, parser: &mut crate::res::arsc::ChunkParser) {
        let cs = parser.chunk_start();
        let pos = parser.position();
        let hs = parser.header_size();
        let bytes_read = (pos - cs) as usize;
        if hs > bytes_read {
            let _ = parser.skip(hs - bytes_read);
        }
    }
    fn render_attribute(
        &mut self,
        index: usize,
        attributes: &[Attribute],
        pool: &Option<StringPool>,
        resource_map: &[u32],
        has_raw_values: bool,
    ) -> (String, String, String) {
        let (a_ns, name, name_id) =
            self.render_attribute_name(attributes, index, pool, resource_map);
        let attr = &attributes[index];
        let value = self.render_attribute_value(attr, name_id, pool, has_raw_values);
        (a_ns, name, value)
    }
    fn render_attribute_name(
        &mut self,
        attributes: &[Attribute],
        index: usize,
        pool: &Option<StringPool>,
        resource_map: &[u32],
    ) -> (String, String, u32) {
        let attr = &attributes[index];
        let name_id = if attr.name >= 0 && (attr.name as usize) < resource_map.len() {
            resource_map[attr.name as usize]
        } else {
            0
        };
        let a_ns = if attr.ns < 0 {
            if pkg_of(name_id) == APP_PACKAGE_ID {
                ANDROID_RES_NS_AUTO.to_string()
            } else if pkg_of(name_id) == SYS_PACKAGE_ID {
                ANDROID_RES_NS.to_string()
            } else {
                String::new()
            }
        } else {
            let uri = pool.as_ref().and_then(|p| p.get_string(attr.ns as i64));
            match uri {
                Some(u) if !u.is_empty() => u,
                _ => {
                    if pkg_of(name_id) == APP_PACKAGE_ID {
                        ANDROID_RES_NS_AUTO.to_string()
                    } else {
                        ANDROID_RES_NS.to_string()
                    }
                }
            }
        };
        if name_id != 0 {
            if let Some(spec) = self.table.get().resolve_spec(name_id) {
                return (a_ns, spec.name.clone(), name_id);
            }
        }
        let mut name = pool
            .as_ref()
            .and_then(|p| p.get_string(attr.name as i64))
            .unwrap_or_default();
        if name_id != 0 {
            let target = {
                let table = self.table.get();
                table
                    .main_group
                    .or_else(|| table.get_package_group_index(SYS_PACKAGE_ID))
            };
            if let Some(gi) = target {
                let group_id = self.table.get().package_groups[gi].id;
                if !self.skip_unresolved && pkg_of(name_id) == group_id {
                    let type_id = type_of(name_id);
                    let entry_id = entry_of(name_id);
                    if name.is_empty() {
                        name = format!("{}0x{:08x}", DUMMY_PREFIX, name_id);
                    }
                    if let Some(table) = self.table.as_mut() {
                        let pkg = table.package_groups[gi].base_mut();
                        if !pkg.type_specs.contains_key(&type_id) {
                            let _ = pkg.add_type_spec(type_id, "attr");
                            pkg.add_type(type_id, "");
                        }
                        if pkg
                            .add_entry_spec(group_id, type_id, entry_id, &name)
                            .is_ok()
                        {
                            if let Some(spec) = pkg.get_entry_spec(group_id, type_id, entry_id) {
                                name = spec.name.clone();
                            }
                            let _ = pkg.add_entry(
                                group_id,
                                type_id,
                                entry_id,
                                "",
                                ResValue::Bag(BagValue::Attr(AttrData::default_attr())),
                            );
                        }
                    } else {
                        self.spec_conflict = true;
                    }
                }
            }
        }
        (a_ns, name, name_id)
    }
    fn render_attribute_value(
        &mut self,
        attr: &Attribute,
        name_id: u32,
        pool: &Option<StringPool>,
        has_raw_values: bool,
    ) -> String {
        if has_raw_values && !self.ignore_raw_values {
            if let Some(raw) = pool.as_ref().and_then(|p| p.get_str(attr.raw_value as i64)) {
                return raw.to_string();
            }
        }
        let value: Option<ResValue> = if attr.value_type == TYPE_STRING {
            pool.as_ref()
                .and_then(|p| p.get_text(attr.value_data as i64))
                .map(|text| ResValue::Str { text })
        } else {
            ResValue::parse_item(self.ref_group_id(), attr.value_type, attr.value_data)
        };
        let mut decoded: Option<String> = None;
        if let Some(value) = &value {
            if name_id != 0 {
                let mut pending_type: Option<u8> = None;
                {
                    let table = self.table.get();
                    if let Some(entry) = table.resolve_entry(name_id) {
                        if let ResValue::Bag(BagValue::Attr(attr_data)) = &entry.value {
                            let is_explicit_type = !matches!(
                                attr.value_type,
                                TYPE_NULL
                                    | TYPE_REFERENCE
                                    | TYPE_DYNAMIC_REFERENCE
                                    | TYPE_ATTRIBUTE
                                    | TYPE_DYNAMIC_ATTRIBUTE
                            );
                            if is_explicit_type && !has_symbols_for_value(attr_data, value) {
                                if attr_data.would_add_value_type(attr.value_type) {
                                    self.mutation_conflict = true;
                                }
                                pending_type = Some(attr.value_type);
                            }
                            decoded = Some(attr_format_value(attr_data, table, value, true));
                        }
                    }
                }
                if let Some(value_type) = pending_type {
                    if self.table.as_mut().is_some() {
                        self.pending_mutations.push((name_id, value_type));
                    }
                }
            } else {
                let default_attr = AttrData::default_attr();
                decoded = Some(attr_format_value(
                    &default_attr,
                    self.table.get(),
                    value,
                    true,
                ));
            }
        }
        match decoded {
            Some(d) => d,
            None => {
                if let Some(value) = &value {
                    let default_attr = AttrData::default_attr();
                    attr_format_value(&default_attr, self.table.get(), value, true)
                } else {
                    String::new()
                }
            }
        }
    }
    fn ref_group_id(&self) -> u8 {
        match self.table.get().main_package_group() {
            Some(g) => g.id,
            None => SYS_PACKAGE_ID,
        }
    }
}
fn has_symbols_for_value(attr: &AttrData, value: &ResValue) -> bool {
    let data = match value.primitive_type() {
        Some(t) if t == TYPE_INT_DEC || t == TYPE_INT_HEX => value.primitive_data().unwrap_or(0),
        _ => return false,
    };
    match attr.kind {
        AttrKind::Enum => attr.symbols.iter().any(|s| s.value == data),
        AttrKind::Flags => {
            let mut sorted: Vec<&Symbol> = attr.symbols.iter().collect();
            sorted.sort_by(|a, b| {
                let bc_a = (a.value as u32).count_ones();
                let bc_b = (b.value as u32).count_ones();
                bc_b.cmp(&bc_a).then(a.value.cmp(&b.value))
            });
            if data == 0 {
                return attr.symbols.iter().any(|s| s.value == 0);
            }
            let mut mask: i32 = 0;
            for symbol in &sorted {
                let flag = symbol.value;
                if (data & flag) != flag || (mask & flag) == flag {
                    continue;
                }
                mask |= flag;
                if mask == data {
                    return true;
                }
            }
            false
        }
        AttrKind::Plain => false,
    }
}
pub fn encode_attr_value(text: &crate::res::stringpool::Text, attr_type: u32) -> String {
    encode_attribute_value_typed(text, attr_type)
}
