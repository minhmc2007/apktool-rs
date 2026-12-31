// DEX file reader, ported from dexlib2's DexBacked parsing.
use super::model::*;

struct R<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    fn u8(&mut self) -> Result<u8, String> {
        if self.p >= self.d.len() {
            return Err("eof".into());
        }
        let v = self.d[self.p];
        self.p += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16, String> {
        if self.p + 2 > self.d.len() {
            return Err("eof".into());
        }
        let v = u16::from_le_bytes([self.d[self.p], self.d[self.p + 1]]);
        self.p += 2;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, String> {
        if self.p + 4 > self.d.len() {
            return Err("eof".into());
        }
        let v = u32::from_le_bytes([self.d[self.p], self.d[self.p + 1], self.d[self.p + 2], self.d[self.p + 3]]);
        self.p += 4;
        Ok(v)
    }
    fn i32(&mut self) -> Result<i32, String> {
        self.u32().map(|v| v as i32)
    }
    fn uleb(&mut self) -> Result<u32, String> {
        let mut result = 0u32;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            result |= ((b & 0x7f) as u32) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 35 {
                return Err("uleb overflow".into());
            }
        }
        Ok(result)
    }
    fn sleb(&mut self) -> Result<i32, String> {
        let mut result = 0i32;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            result |= ((b & 0x7f) as i32) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                if b & 0x40 != 0 && shift < 32 {
                    result |= -1i32 << shift;
                }
                break;
            }
            if shift > 35 {
                return Err("sleb overflow".into());
            }
        }
        Ok(result)
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.p + n > self.d.len() {
            return Err("eof".into());
        }
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn skip(&mut self, n: usize) {
        self.p = (self.p + n).min(self.d.len());
    }
    fn at(&self, off: usize) -> Result<R<'a>, String> {
        if off > self.d.len() {
            return Err(format!("offset {} out of bounds", off));
        }
        Ok(R { d: self.d, p: off })
    }
}

/// MUTF-8 decoding to exact UTF-16 units (Java modified UTF-8; lone surrogates
/// are preserved as-is, matching Java String semantics).
pub fn mutf8_to_utf16(data: &[u8]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if b == 0 {
            break;
        }
        if b < 0x80 {
            out.push(b as u16);
            i += 1;
        } else if (0xC0..0xE0).contains(&b) && i + 1 < data.len() {
            out.push(((((b & 0x1F) as u32) << 6) | ((data[i + 1] & 0x3F) as u32)) as u16);
            i += 2;
        } else if (0xE0..0xF0).contains(&b) && i + 2 < data.len() {
            let unit = (((b & 0x0F) as u32) << 12)
                | (((data[i + 1] & 0x3F) as u32) << 6)
                | ((data[i + 2] & 0x3F) as u32);
            out.push(unit as u16);
            i += 3;
        } else {
            out.push(0xFFFD);
            i += 1;
        }
    }
    out
}

/// Convenience: MUTF-8 to String (lossy for lone surrogates).
pub fn mutf8_to_string(data: &[u8]) -> String {
    String::from_utf16_lossy(&mutf8_to_utf16(data))

}

pub fn api_level_for_version(magic: &[u8]) -> i32 {
    match &magic[4..7] {
        b"035" => 3,
        b"036" => 5,
        b"037" => 8,
        b"038" => 14,
        b"039" => 24,
        _ => 3,
    }
}

struct Ctx<'a> {
    strings: &'a [String],
    type_ids: &'a [u32],
    proto_params: Vec<Vec<u16>>,
}

impl Dex {
    pub fn parse(data: &[u8]) -> Result<Dex, String> {
        let mut r = R { d: data, p: 0 };
        let magic = r.bytes(8)?.to_vec();
        if &magic[0..2] != b"de" {
            return Err("Not a dex file (bad magic)".into());
        }
        let api_level = api_level_for_version(&magic);
        r.skip(4 + 20); // checksum + sha1
        let _file_size = r.u32()?;
        let _header_size = r.u32()?;
        let _endian_tag = r.u32()?;
        let _link_size = r.u32()?;
        let _link_off = r.u32()?;
        let _map_off = r.u32()?;
        let string_ids_size = r.u32()?;
        let string_ids_off = r.u32()?;
        let type_ids_size = r.u32()?;
        let type_ids_off = r.u32()?;
        let _proto_ids_size = r.u32()?;
        let _proto_ids_off = r.u32()?;
        let _field_ids_size = r.u32()?;
        let _field_ids_off = r.u32()?;
        let _method_ids_size = r.u32()?;
        let _method_ids_off = r.u32()?;
        let class_defs_size = r.u32()?;
        let class_defs_off = r.u32()?;

        // Strings.
        let mut string_data_offsets = Vec::with_capacity(string_ids_size as usize);
        {
            let mut sr = r.at(string_ids_off as usize)?;
            for _ in 0..string_ids_size {
                string_data_offsets.push(sr.u32()?);
            }
        }
        let mut strings: Vec<String> = Vec::with_capacity(string_ids_size as usize);
        let mut utf16_overrides: std::collections::HashMap<u32, Vec<u16>> = std::collections::HashMap::new();
        for (idx, &off) in string_data_offsets.iter().enumerate() {
            let mut dr = r.at(off as usize)?;
            let _utf16_len = dr.uleb()?;
            let start = dr.p;
            let mut end = start;
            while end < data.len() && data[end] != 0 {
                end += 1;
            }
            let units = mutf8_to_utf16(&data[start..end]);
            match String::from_utf16(&units) {
                Ok(s) => strings.push(s),
                Err(_) => {
                    // Lone surrogates: keep raw units for exact re-emission.
                    strings.push(String::from_utf16_lossy(&units));
                    utf16_overrides.insert(idx as u32, units);
                }
            }
        }

        // Types.
        let mut type_ids: Vec<u32> = Vec::with_capacity(type_ids_size as usize);
        {
            let mut tr = r.at(type_ids_off as usize)?;
            for _ in 0..type_ids_size {
                type_ids.push(tr.u32()?);
            }
        }

        // Protos.
        let mut proto_ids: Vec<ProtoId> = Vec::new();
        {
            if std::env::var("APKTOOL_DEBUG").is_ok() {
                eprintln!("header: string={} type={} proto={} proto_off={} field={} method={} class={}",
                    string_ids_size, type_ids_size, _proto_ids_size, _proto_ids_off, _field_ids_size, _method_ids_size, class_defs_size);
            }
            let map = read_proto_section(data, _proto_ids_off as usize, _proto_ids_size, &mut r)?;
            proto_ids = map;
        }

        // Fields.
        let mut field_ids: Vec<FieldId> = Vec::with_capacity(_field_ids_size as usize);
        {
            let mut fr = r.at(_field_ids_off as usize)?;
            for _ in 0.._field_ids_size {
                let class = fr.u16()?;
                let type_ = fr.u16()?;
                let name = fr.u32()?;
                field_ids.push(FieldId { class, type_, name });
            }
        }

        // Methods.
        let mut method_ids: Vec<MethodId> = Vec::with_capacity(_method_ids_size as usize);
        {
            let mut mr = r.at(_method_ids_off as usize)?;
            for _ in 0.._method_ids_size {
                let class = mr.u16()?;
                let proto = mr.u16()?;
                let name = mr.u32()?;
                method_ids.push(MethodId { class, proto, name });
            }
        }

        let ctx = Ctx {
            strings: &strings,
            type_ids: &type_ids,
            proto_params: proto_ids.iter().map(|p| p.params.clone()).collect(),
        };

        // Method handles + call sites (from map).
        let (mh_off, mh_size, cs_off, _cs_size) = read_map(data, _map_off as usize)?;
        let mut handles: Vec<MethodHandle> = Vec::new();
        if mh_off > 0 {
            let mut hr = r.at(mh_off as usize)?;
            for _ in 0..mh_size {
                let t = hr.u16()?;
                let _reserved = hr.u16()?;
                let fidx = hr.u16()?;
                handles.push(MethodHandle {
                    kind: t,
                    is_field: t <= 0x04,
                    field_or_method: fidx,
                });
            }
        }
        let mut call_sites: Vec<CallSite> = Vec::new();
        if cs_off > 0 {
            // call_site_ids: array of offsets to encoded arrays.
            let mut csr = r.at(cs_off as usize)?;
            let mut offsets = Vec::new();
            for _ in 0.._cs_size {
                offsets.push(csr.u32()?);
            }
            for off in offsets {
                let mut ar = r.at(off as usize)?;
                let values = read_encoded_array(&mut ar)?;
                if let Some(cs) = decode_call_site(&values, &strings) {
                    call_sites.push(cs);
                }
            }
        }

        // Class defs.
        let mut class_defs: Vec<ClassDef> = Vec::with_capacity(class_defs_size as usize);
        let mut cr = r.at(class_defs_off as usize)?;
        for _ in 0..class_defs_size {
            let class_idx = cr.u32()?;
            let access = cr.u32()?;
            let super_idx = cr.u32()?;
            let interfaces_off = cr.u32()?;
            let source_file_idx = cr.u32()?;
            let annotations_off = cr.u32()?;
            let class_data_off = cr.u32()?;
            let static_values_off = cr.u32()?;

            let superclass = if super_idx != 0xFFFFFFFF { Some(super_idx as u16) } else { None };
            let interfaces = if interfaces_off != 0 {
                let mut lr = r.at(interfaces_off as usize)?;
                let size = lr.u32()?;
                let mut v = Vec::with_capacity(size as usize);
                for _ in 0..size {
                    v.push(lr.u16()?);
                }
                v
            } else {
                Vec::new()
            };
            let source_file = if source_file_idx != 0xFFFFFFFF {
                strings.get(source_file_idx as usize).cloned()
            } else {
                None
            };

            // Class data (fields/methods) with annotation directory + static values.
            let ann = read_class_annotations(&mut r, annotations_off, static_values_off)?;
            let field_annotations = ann.field_annotations;
            let method_annotations = ann.method_annotations;
            let param_annotations = ann.param_annotations;
            let class_annotations = ann.class_annotations;
            let static_values = ann.static_values;

            let class_data = if class_data_off != 0 {
                Some(Self::read_class_data(
                    &mut r,
                    class_data_off as usize,
                    &field_annotations,
                    &method_annotations,
                    &param_annotations,
                    &static_values,
                    &method_ids,
                    &ctx,
                )?)
            } else {
                None
            };

            class_defs.push(ClassDef {
                class: class_idx as u16,
                access,
                superclass,
                interfaces,
                source_file,
                class_data,
                annotations: class_annotations,
                static_values,
            });
        }

        Ok(Dex {
            strings,
            type_ids,
            proto_ids,
            field_ids,
            method_ids,
            class_defs,
            method_handles: handles,
            call_sites,
            api_level,
            utf16_overrides,
            data: data.to_vec(),
        })
    }

    fn read_class_data(
        r: &mut R,
        off: usize,
        field_annotations: &[(u32, Vec<Annotation>)],
        method_annotations: &[(u32, Vec<Annotation>)],
        param_annotations: &[(u32, Vec<Vec<Annotation>>)],
        static_values: &[EncodedValue],
        method_ids: &[MethodId],
        ctx: &Ctx,
    ) -> Result<ClassData, String> {
        let mut br = r.at(off)?;
        let static_fields_size = br.uleb()?;
        let instance_fields_size = br.uleb()?;
        let direct_methods_size = br.uleb()?;
        let virtual_methods_size = br.uleb()?;

        let mut static_fields: Vec<DexField> = Vec::with_capacity(static_fields_size as usize);
        let mut field_idx: u32 = 0;
        for i in 0..static_fields_size {
            field_idx += br.uleb()?;
            let access = br.uleb()?;
            // Static values attach in order.
            let initial_value = static_values.get(i as usize).cloned();
            let annotations = field_annotations
                .iter()
                .find(|(idx, _)| *idx == field_idx)
                .map(|(_, a)| a.clone())
                .unwrap_or_default();
            static_fields.push(DexField {
                access,
                field_idx,
                initial_value,
                annotations,
            });
        }
        let mut instance_fields: Vec<DexField> = Vec::with_capacity(instance_fields_size as usize);
        let mut field_idx = 0u32;
        for _ in 0..instance_fields_size {
            field_idx += br.uleb()?;
            let access = br.uleb()?;
            let annotations = field_annotations
                .iter()
                .find(|(idx, _)| *idx == field_idx)
                .map(|(_, a)| a.clone())
                .unwrap_or_default();
            instance_fields.push(DexField {
                access,
                field_idx,
                initial_value: None,
                annotations,
            });
        }

        let mut read_method = |br: &mut R, method_idx: u32| -> Result<DexMethod, String> {
            let access = br.uleb()?;
            let code_off = br.uleb()?;
            let mut code = None;
            if code_off != 0 {
                code = Some(Self::read_code(r, code_off as usize)?);
            }
            let annotations = method_annotations
                .iter()
                .find(|(idx, _)| *idx == method_idx)
                .map(|(_, a)| a.clone())
                .unwrap_or_default();
            let panns = param_annotations
                .iter()
                .find(|(idx, _)| *idx == method_idx)
                .map(|(_, a)| a.clone())
                .unwrap_or_default();
            Ok(DexMethod {
                access,
                method_idx,
                code,
                annotations,
                param_annotations: panns,
            })
        };

        let mut direct_methods = Vec::with_capacity(direct_methods_size as usize);
        let mut method_idx: u32 = 0;
        for _ in 0..direct_methods_size {
            method_idx += br.uleb()?;
            direct_methods.push(read_method(&mut br, method_idx)?);
        }
        let mut virtual_methods = Vec::with_capacity(virtual_methods_size as usize);
        let mut method_idx = 0u32;
        for _ in 0..virtual_methods_size {
            method_idx += br.uleb()?;
            virtual_methods.push(read_method(&mut br, method_idx)?);
        }

        // Parse debug info in a second pass (needs method context).
        for methods in [&mut direct_methods, &mut virtual_methods] {
            for method in methods.iter_mut() {
                if let Some(code) = method.code.as_mut() {
                    if code.debug_raw_off != 0 {
                        let mid = method_ids.get(method.method_idx as usize);
                        let (is_static, param_types) = match mid {
                            Some(m) => (
                                method.access & 0x0008 != 0,
                                ctx.proto_params(m.proto),
                            ),
                            None => (method.access & 0x0008 != 0, Vec::new()),
                        };
                        code.debug = Some(Self::read_debug_info(
                            r,
                            code.debug_raw_off as usize,
                            &code.insns,
                            code.registers,
                            is_static,
                            &param_types,
                            ctx,
                        )?);
                    }
                }
            }
        }

        Ok(ClassData {
            static_fields,
            instance_fields,
            direct_methods,
            virtual_methods,
        })
    }

    fn read_code(r: &mut R, off: usize) -> Result<Code, String> {
        let mut cr = r.at(off)?;
        let registers = cr.u16()?;
        let ins = cr.u16()?;
        let outs = cr.u16()?;
        let tries_size = cr.u16()?;
        let debug_info_off = cr.u32()?;
        let insns_size = cr.u32()?;
        let mut insns = Vec::with_capacity(insns_size as usize);
        for _ in 0..insns_size {
            insns.push(cr.u16()?);
        }
        let insns_decoded = super::format::decode_instructions(&insns);

        // Tries (after optional padding to 4-byte alignment).
        let mut tries: Vec<TryBlock> = Vec::new();
        if tries_size > 0 {
            if insns_size % 2 == 1 {
                cr.skip(2);
            }
            let mut try_offsets = Vec::with_capacity(tries_size as usize);
            for _ in 0..tries_size {
                let start_addr = cr.u32()?;
                let insn_count = cr.u16()?;
                let handler_off = cr.u16()?;
                try_offsets.push((start_addr, insn_count, handler_off));
            }
            let handlers_list_start = cr.p;
            for (start_addr, insn_count, handler_off) in try_offsets {
                let mut hr = R {
                    d: cr.d,
                    p: handlers_list_start + handler_off as usize,
                };
                let mut handlers = Vec::new();
                let size = hr.sleb()?;
                if size > 0 {
                    for _ in 0..size {
                        let type_idx = hr.uleb()?;
                        let addr = hr.uleb()?;
                        handlers.push(ExceptionHandler {
                            exception_type: Some(type_idx as u16),
                            handler_addr: addr,
                        });
                    }
                } else {
                    for _ in 0..(-size) {
                        let type_idx = hr.uleb()?;
                        let addr = hr.uleb()?;
                        handlers.push(ExceptionHandler {
                            exception_type: Some(type_idx as u16),
                            handler_addr: addr,
                        });
                    }
                    let catch_all = hr.uleb()?;
                    handlers.push(ExceptionHandler {
                        exception_type: None,
                        handler_addr: catch_all,
                    });
                }
                tries.push(TryBlock {
                    start_addr,
                    insn_count,
                    handlers,
                });
            }
        }

        Ok(Code {
            registers,
            ins,
            outs,
            tries,
            debug: None,
            insns,
            insns_decoded,
            debug_raw_off: debug_info_off,
        })
    }

    fn read_debug_info(
        r: &mut R,
        off: usize,
        insns: &[u16],
        register_count: u16,
        is_static: bool,
        param_types: &[u16],
        ctx: &Ctx,
    ) -> Result<DebugInfo, String> {
        let mut dr = r.at(off)?;
        let line_start = dr.uleb()? as i32;
        let param_count = dr.uleb()?;
        let mut param_names: Vec<Option<String>> = Vec::with_capacity(param_count as usize);
        for _ in 0..param_count {
            let idx = dr.uleb()? as i64 - 1;
            if idx < 0 {
                param_names.push(None);
            } else {
                param_names.push(ctx.strings.get(idx as usize).cloned());
            }
        }

        // Compute lastInstructionAddress: insns_size - codeUnits(last instruction).
        let insns_list = super::format::decode_instructions(insns);
        let last_insn_address = if insns_list.is_empty() {
            0
        } else {
            let total: u32 = insns.len() as u32;
            total - insns_list.last().map(|i| i.code_units).unwrap_or(0)
        };

        // Build the locals table from parameters (Java DebugInfoImpl semantics).
        #[derive(Clone, Default)]
        struct LocalInfo {
            name: Option<String>,
            type_: Option<u16>,
            signature: Option<String>,
        }
        let empty_local = LocalInfo::default();
        let mut locals: Vec<LocalInfo> = vec![empty_local.clone(); register_count as usize];

        // First, parameters go at the beginning of locals (disregarding wide types).
        let mut parameter_index = 0usize;
        if !is_static {
            locals[parameter_index] = LocalInfo {
                name: Some("this".to_string()),
                type_: None,
                signature: None,
            };
            parameter_index += 1;
        }
        // Parameter list = param_types with names from param_names (aligned by index).
        let mut param_locals: Vec<LocalInfo> = Vec::new();
        for (i, &pt) in param_types.iter().enumerate() {
            let name = param_names.get(i).and_then(|n| n.clone());
            param_locals.push(LocalInfo {
                name,
                type_: Some(pt),
                signature: None,
            });
        }
        for pl in param_locals {
            if parameter_index < locals.len() {
                locals[parameter_index] = pl;
                parameter_index += 1;
            }
        }

        if parameter_index < locals.len() {
            // Push parameter locals to their appropriate registers, starting from the end.
            let mut local_index = register_count as i64 - 1;
            let mut pi = parameter_index as i64;
            loop {
                pi -= 1;
                if pi <= -1 {
                    break;
                }
                let current = locals[pi as usize].clone();
                let is_wide = current
                    .type_
                    .map(|t| ctx.type_str(t) == "J" || ctx.type_str(t) == "D")
                    .unwrap_or(false);
                if is_wide {
                    local_index -= 1;
                    if local_index == pi {
                        break;
                    }
                }
                locals[local_index as usize] = current;
                locals[pi as usize] = empty_local.clone();
                local_index -= 1;
                if pi == 0 {
                    break;
                }
            }
        }

        // Debug opcodes.
        let mut items: Vec<DebugItem> = Vec::new();
        let mut code_address: i64 = 0;
        let mut line_number: i64 = line_start as i64;
        loop {
            if code_address > last_insn_address as i64 {
                break;
            }
            let next = match dr.u8() {
                Ok(v) => v,
                Err(_) => break,
            };
            match next {
                0x00 => break, // END_SEQUENCE
                0x01 => {
                    code_address += dr.uleb()? as i64;
                }
                0x02 => {
                    line_number += dr.sleb()? as i64;
                }
                0x03 | 0x04 => {
                    let register = dr.uleb()?;
                    let name_idx = dr.uleb()? as i64 - 1;
                    let type_idx = dr.uleb()? as i64 - 1;
                    let signature = if next == 0x04 {
                        let sig_idx = dr.uleb()? as i64 - 1;
                        if sig_idx >= 0 {
                            ctx.strings.get(sig_idx as usize).cloned()
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let name = if name_idx >= 0 {
                        ctx.strings.get(name_idx as usize).cloned()
                    } else {
                        None
                    };
                    let type_ = if type_idx >= 0 { Some(type_idx as u16) } else { None };
                    if (register as usize) < locals.len() {
                        locals[register as usize] = LocalInfo {
                            name: name.clone(),
                            type_,
                            signature: signature.clone(),
                        };
                    }
                    items.push(DebugItem::StartLocal {
                        code_address: code_address as u32,
                        register,
                        name,
                        type_,
                        signature,
                    });
                }
                0x05 => {
                    // END_LOCAL: uses the locals table info.
                    let register = dr.uleb()?;
                    let mut info = empty_local.clone();
                    if (register as usize) < locals.len() {
                        info = locals[register as usize].clone();
                    }
                    items.push(DebugItem::EndLocal {
                        code_address: code_address as u32,
                        register,
                        name: info.name,
                        type_: info.type_,
                        signature: info.signature,
                    });
                }
                0x06 => {
                    // RESTART_LOCAL
                    let register = dr.uleb()?;
                    let mut info = empty_local.clone();
                    if (register as usize) < locals.len() {
                        info = locals[register as usize].clone();
                    }
                    items.push(DebugItem::RestartLocal {
                        code_address: code_address as u32,
                        register,
                        name: info.name,
                        type_: info.type_,
                        signature: info.signature,
                    });
                }
                0x07 => {
                    items.push(DebugItem::PrologueEnd {
                        code_address: code_address as u32,
                    });
                }
                0x08 => {
                    items.push(DebugItem::EpilogueBegin {
                        code_address: code_address as u32,
                    });
                }
                0x09 => {
                    let idx = dr.uleb()? as i64 - 1;
                    items.push(DebugItem::SetSourceFile {
                        code_address: code_address as u32,
                        source_file: if idx >= 0 {
                            ctx.strings.get(idx as usize).cloned()
                        } else {
                            None
                        },
                    });
                }
                _ => {
                    let adjusted = next as i32 - 0x0A;
                    code_address += (adjusted / 15) as i64;
                    line_number += (adjusted % 15 - 4) as i64;
                    if code_address > last_insn_address as i64 {
                        break;
                    }
                    items.push(DebugItem::LineNumber {
                        code_address: code_address as u32,
                        line: line_number as i32,
                    });
                }
            }
        }

        Ok(DebugInfo {
            line_start,
            param_names,
            items,
        })
    }
}

impl<'a> Ctx<'a> {
    fn type_str(&self, idx: u16) -> &str {
        let s = self.type_ids.get(idx as usize).and_then(|&s| self.strings.get(s as usize));
        s.map(|s| s.as_str()).unwrap_or("")
    }
    fn proto_params(&self, proto: u16) -> Vec<u16> {
        self.proto_params.get(proto as usize).cloned().unwrap_or_default()
    }
}

fn read_proto_section(
    data: &[u8],
    off: usize,
    size: u32,
    r: &mut R,
) -> Result<Vec<ProtoId>, String> {
    let mut out: Vec<ProtoId> = Vec::with_capacity(size as usize);
    let mut pr = r.at(off)?;
    for _ in 0..size {
        // proto_id_item: shorty u4 @0, return_type u2 @4, 2 pad bytes, parameters_off u4 @8.
        let shorty = pr.u32()?;
        let return_type = pr.u16()?;
        pr.skip(2);
        let params_off = pr.u32()?;
        let params = if params_off != 0 {
            let mut lr = R { d: data, p: params_off as usize };
            let n = lr.u32()?;
            let mut v = Vec::with_capacity(n as usize);
            for _ in 0..n {
                v.push(lr.u16()?);
            }
            v
        } else {
            Vec::new()
        };
        out.push(ProtoId { shorty, return_type, params });
    }
    Ok(out)
}

/// Reads the map list to find method handles and call sites sections.
fn read_map(data: &[u8], map_off: usize) -> Result<(u32, u32, u32, u32), String> {
    if map_off == 0 || map_off + 4 > data.len() {
        return Ok((0, 0, 0, 0));
    }
    let mut p = map_off;
    let size = u32::from_le_bytes([data[p], data[p + 1], data[p + 2], data[p + 3]]) as usize;
    p += 4;
    let mut mh = (0u32, 0u32);
    let mut cs = (0u32, 0u32);
    for _ in 0..size {
        if p + 12 > data.len() {
            break;
        }
        let type_ = u16::from_le_bytes([data[p], data[p + 1]]);
        let _unused = u16::from_le_bytes([data[p + 2], data[p + 3]]);
        let item_size = u32::from_le_bytes([data[p + 4], data[p + 5], data[p + 6], data[p + 7]]);
        let off = u32::from_le_bytes([data[p + 8], data[p + 9], data[p + 10], data[p + 11]]);
        if type_ == 0x0198 {
            mh = (off, item_size);
        } else if type_ == 0x0199 {
            cs = (off, item_size);
        }
        p += 12;
    }
    Ok((mh.0, mh.1, cs.0, cs.1))
}

struct ClassAnnResult {
    field_annotations: Vec<(u32, Vec<Annotation>)>,
    method_annotations: Vec<(u32, Vec<Annotation>)>,
    param_annotations: Vec<(u32, Vec<Vec<Annotation>>)>,
    class_annotations: Vec<Annotation>,
    static_values: Vec<EncodedValue>,
}

fn read_class_annotations(
    r: &mut R,
    annotations_off: u32,
    static_values_off: u32,
) -> Result<ClassAnnResult, String> {
    let mut res = ClassAnnResult {
        field_annotations: Vec::new(),
        method_annotations: Vec::new(),
        param_annotations: Vec::new(),
        class_annotations: Vec::new(),
        static_values: Vec::new(),
    };
    if annotations_off != 0 {
        let mut dr = r.at(annotations_off as usize)?;
        let class_annotations_off = dr.u32()?;
        let fields_size = dr.u32()?;
        let methods_size = dr.u32()?;
        let parameters_size = dr.u32()?;

        for _ in 0..fields_size {
            let fidx = dr.u32()?;
            let set_off = dr.u32()?;
            let anns = read_annotation_set(r, set_off as usize)?;
            res.field_annotations.push((fidx, anns));
        }
        for _ in 0..methods_size {
            let midx = dr.u32()?;
            let set_off = dr.u32()?;
            let anns = read_annotation_set(r, set_off as usize)?;
            res.method_annotations.push((midx, anns));
        }
        for _ in 0..parameters_size {
            let midx = dr.u32()?;
            let set_ref_off = dr.u32()?;
            // annotation_set_ref_list
            let mut rr = r.at(set_ref_off as usize)?;
            let count = rr.u32()?;
            let mut sets = Vec::with_capacity(count as usize);
            let mut set_offs = Vec::with_capacity(count as usize);
            for _ in 0..count {
                set_offs.push(rr.u32()?);
            }
            for soff in set_offs {
                if soff == 0 {
                    sets.push(Vec::new());
                } else {
                    sets.push(read_annotation_set(r, soff as usize)?);
                }
            }
            res.param_annotations.push((midx, sets));
        }
        if class_annotations_off != 0 {
            res.class_annotations = read_annotation_set(r, class_annotations_off as usize)?;
        }
    }
    if static_values_off != 0 {
        let mut sr = r.at(static_values_off as usize)?;
        res.static_values = read_encoded_array(&mut sr)?;
    }
    Ok(res)
}

fn read_annotation_set(r: &mut R, off: usize) -> Result<Vec<Annotation>, String> {
    let mut sr = r.at(off)?;
    let count = sr.u32()?;
    let mut offsets = Vec::with_capacity(count as usize);
    for _ in 0..count {
        offsets.push(sr.u32()?);
    }
    let mut out = Vec::new();
    for aoff in offsets {
        let mut ar = r.at(aoff as usize)?;
        let visibility = ar.u8()?;
        let mut ann = read_encoded_annotation(&mut ar)?;
        ann.visibility = visibility;
        out.push(ann);
    }
    Ok(out)
}

fn read_encoded_annotation(ar: &mut R) -> Result<Annotation, String> {
    let type_ = ar.uleb()? as u16;
    let size = ar.uleb()?;
    let mut elements = Vec::with_capacity(size as usize);
    for _ in 0..size {
        let name = ar.uleb()?;
        let value = read_encoded_value(ar)?;
        elements.push(AnnotationElement { name, value });
    }
    Ok(Annotation {
        visibility: 0,
        type_,
        elements,
    })
}

fn read_encoded_array(ar: &mut R) -> Result<Vec<EncodedValue>, String> {
    let size = ar.uleb()?;
    let mut out = Vec::with_capacity(size as usize);
    for _ in 0..size {
        out.push(read_encoded_value(ar)?);
    }
    Ok(out)
}

fn read_encoded_value(ar: &mut R) -> Result<EncodedValue, String> {
    // dexlib2 ValueType constants.
    const VT_BYTE: u8 = 0x00;
    const VT_SHORT: u8 = 0x02;
    const VT_CHAR: u8 = 0x03;
    const VT_INT: u8 = 0x04;
    const VT_LONG: u8 = 0x06;
    const VT_FLOAT: u8 = 0x10;
    const VT_DOUBLE: u8 = 0x11;
    const VT_METHOD_TYPE: u8 = 0x15;
    const VT_METHOD_HANDLE: u8 = 0x16;
    const VT_STRING: u8 = 0x17;
    const VT_TYPE: u8 = 0x18;
    const VT_FIELD: u8 = 0x19;
    const VT_METHOD: u8 = 0x1a;
    const VT_ENUM: u8 = 0x1b;
    const VT_ARRAY: u8 = 0x1c;
    const VT_ANNOTATION: u8 = 0x1d;
    const VT_NULL: u8 = 0x1e;
    const VT_BOOLEAN: u8 = 0x1f;

    let header = ar.u8()?;
    let value_type = header & 0x1f;
    let value_arg = (header >> 5) & 0x7;

    fn read_bytes(ar: &mut R, n: usize) -> Result<u64, String> {
        let mut v: u64 = 0;
        for i in 0..n {
            let b = ar.u8()?;
            v |= (b as u64) << (8 * i);
        }
        Ok(v)
    }
    /// readSizedInt: sign-extend from the top byte.
    fn sized_int(ar: &mut R, n: usize) -> Result<i32, String> {
        let v = read_bytes(ar, n)? as i64;
        let shift = 64 - 8 * n;
        Ok(((v << shift) >> shift) as i32)
    }
    /// readSizedSmallUint: zero-extend.
    fn sized_uint(ar: &mut R, n: usize) -> Result<u32, String> {
        Ok(read_bytes(ar, n)? as u32)
    }
    /// readSizedLong: sign-extend.
    fn sized_long(ar: &mut R, n: usize) -> Result<i64, String> {
        let v = read_bytes(ar, n)? as i64;
        let shift = 64 - 8 * n;
        Ok((v << shift) >> shift)
    }
    /// readSizedRightExtendedInt: bytes are the high-order bytes (float).
    fn sized_right_int(ar: &mut R, n: usize) -> Result<i32, String> {
        Ok((read_bytes(ar, n)? as u32).wrapping_shl(8 * (4 - n) as u32) as i32)
    }
    /// readSizedRightExtendedLong (double).
    fn sized_right_long(ar: &mut R, n: usize) -> Result<i64, String> {
        Ok((read_bytes(ar, n)?).wrapping_shl(8 * (8 - n) as u32) as i64)
    }

    Ok(match value_type {
        VT_BYTE => EncodedValue::Byte(sized_int(ar, 1)? as i8),
        VT_SHORT => EncodedValue::Short(sized_int(ar, value_arg as usize + 1)? as i16),
        VT_CHAR => EncodedValue::Char(sized_uint(ar, value_arg as usize + 1)? as u16),
        VT_INT => EncodedValue::Int(sized_int(ar, value_arg as usize + 1)?),
        VT_LONG => EncodedValue::Long(sized_long(ar, value_arg as usize + 1)?),
        VT_FLOAT => EncodedValue::Float(f32::from_bits(sized_right_int(ar, value_arg as usize + 1)? as u32)),
        VT_DOUBLE => EncodedValue::Double(f64::from_bits(sized_right_long(ar, value_arg as usize + 1)? as u64)),
        VT_STRING => EncodedValue::String(sized_uint(ar, value_arg as usize + 1)?),
        VT_TYPE => EncodedValue::Type(sized_uint(ar, value_arg as usize + 1)? as u16),
        VT_FIELD => EncodedValue::Field(sized_uint(ar, value_arg as usize + 1)? as u16),
        VT_METHOD => EncodedValue::Method(sized_uint(ar, value_arg as usize + 1)? as u16),
        VT_ENUM => EncodedValue::Enum(sized_uint(ar, value_arg as usize + 1)? as u16),
        VT_ARRAY => {
            let size = ar.uleb()?;
            let mut out = Vec::with_capacity(size as usize);
            for _ in 0..size {
                out.push(read_encoded_value(ar)?);
            }
            EncodedValue::Array(out)
        }
        VT_ANNOTATION => EncodedValue::Annotation(read_encoded_annotation(ar)?),
        VT_NULL => EncodedValue::Null,
        VT_BOOLEAN => EncodedValue::Boolean(value_arg == 1),
        VT_METHOD_HANDLE => EncodedValue::MethodHandle(sized_uint(ar, value_arg as usize + 1)? as u16),
        VT_METHOD_TYPE => EncodedValue::MethodProto(sized_uint(ar, value_arg as usize + 1)? as u16),
        _ => return Err(format!("Invalid encoded_value type: 0x{:x}", value_type)),
    })
}

fn decode_call_site(values: &[EncodedValue], strings: &[String]) -> Option<CallSite> {
    if values.len() < 3 {
        return None;
    }
    let method_handle = match &values[0] {
        EncodedValue::MethodHandle(h) => *h,
        _ => return None,
    };
    let method_name = match &values[1] {
        EncodedValue::String(s) => strings.get(*s as usize).cloned().unwrap_or_default(),
        _ => return None,
    };
    let proto = match &values[2] {
        EncodedValue::MethodProto(p) => *p,
        _ => return None,
    };
    Some(CallSite {
        name: method_name.clone(),
        method_name,
        proto,
        method_handle,
        extra_args: values[3..].to_vec(),
    })
}
