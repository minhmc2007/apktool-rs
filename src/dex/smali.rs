use super::model::*;
use super::opcodes::*;
use super::writer::SmaliWriter;
use std::collections::HashMap;
use std::path::Path;
pub fn write_all_classes(dex: &Dex, out_dir: &Path, jobs: usize) -> Result<(), String> {
    write_classes_across_dexes(std::slice::from_ref(&(dex, out_dir)), jobs)
}
pub fn write_classes_across_dexes(dexes: &[(&Dex, &Path)], jobs: usize) -> Result<(), String> {
    let tasks: Vec<(&Dex, &ClassDef, &Path)> = dexes
        .iter()
        .flat_map(|(dex, dir)| dex.class_defs.iter().map(move |cd| (*dex, cd, *dir)))
        .collect();
    if tasks.is_empty() {
        return Ok(());
    }
    if jobs <= 1 {
        for (dex, cd, dir) in tasks {
            write_one_class(dex, cd, dir)?;
        }
        return Ok(());
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let total = tasks.len();
    let error: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    let worker = |error: &std::sync::Mutex<Option<String>>| loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if i >= total {
            break;
        }
        let (dex, cd, dir) = tasks[i];
        if let Err(e) = write_one_class(dex, cd, dir) {
            let mut err = error.lock().unwrap();
            if err.is_none() {
                *err = Some(e);
            }
            break;
        }
    };
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 1..jobs {
            let error = &error;
            handles.push(scope.spawn(move || worker(error)));
        }
        worker(&error);
        for h in handles {
            let _ = h.join();
        }
    });
    if let Some(e) = error.into_inner().unwrap() {
        return Err(e);
    }
    Ok(())
}
fn write_one_class(dex: &Dex, class_def: &ClassDef, out_dir: &Path) -> Result<(), String> {
    let type_ = dex.type_str(class_def.class);
    if !type_.starts_with('L') || !type_.ends_with(';') {
        return Ok(());
    }
    let rel = format!("{}.smali", &type_[1..type_.len() - 1]);
    let path = out_dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = write_class(dex, class_def);
    std::fs::write(&path, out.as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}
const FLAG_CLASS: u8 = 1;
const FLAG_FIELD: u8 = 2;
const FLAG_METHOD: u8 = 4;
const ACCESS_FLAGS: [(u32, &str, u8); 19] = [
    (0x1, "public", FLAG_CLASS | FLAG_FIELD | FLAG_METHOD),
    (0x2, "private", FLAG_CLASS | FLAG_FIELD | FLAG_METHOD),
    (0x4, "protected", FLAG_CLASS | FLAG_FIELD | FLAG_METHOD),
    (0x8, "static", FLAG_CLASS | FLAG_FIELD | FLAG_METHOD),
    (0x10, "final", FLAG_CLASS | FLAG_FIELD | FLAG_METHOD),
    (0x20, "synchronized", FLAG_METHOD),
    (0x40, "volatile", FLAG_FIELD),
    (0x40, "bridge", FLAG_METHOD),
    (0x80, "transient", FLAG_FIELD),
    (0x80, "varargs", FLAG_METHOD),
    (0x100, "native", FLAG_METHOD),
    (0x200, "interface", FLAG_CLASS),
    (0x400, "abstract", FLAG_CLASS | FLAG_METHOD),
    (0x800, "strictfp", FLAG_METHOD),
    (0x1000, "synthetic", FLAG_CLASS | FLAG_FIELD | FLAG_METHOD),
    (0x2000, "annotation", FLAG_CLASS),
    (0x4000, "enum", FLAG_CLASS | FLAG_FIELD),
    (0x10000, "constructor", FLAG_METHOD),
    (0x20000, "declared-synchronized", FLAG_METHOD),
];
fn write_access_flags(w: &mut SmaliWriter, access: u32, kind: u8) {
    for (v, name, kinds) in ACCESS_FLAGS {
        if (kinds & kind) != 0 && (access & v) != 0 {
            w.write_str(name);
            w.write_char(' ');
        }
    }
}
fn is_wide_type(t: &str) -> bool {
    t == "J" || t == "D"
}
fn annotation_visibility(v: u8) -> &'static str {
    match v {
        0x00 => "build",
        0x01 => "runtime",
        0x02 => "system",
        _ => "unknown",
    }
}
fn write_annotation(w: &mut SmaliWriter, dex: &Dex, a: &Annotation) {
    w.write_str(".annotation ");
    w.write_str(annotation_visibility(a.visibility));
    w.write_char(' ');
    w.write_type_idx(dex, a.type_);
    w.write_char('\n');
    w.write_annotation_elements(dex, &a.elements);
    w.write_str(".end annotation\n");
}
fn write_annotations(w: &mut SmaliWriter, dex: &Dex, annotations: &[Annotation]) {
    let mut first = true;
    for a in annotations {
        if !first {
            w.write_char('\n');
        }
        first = false;
        write_annotation(w, dex, a);
    }
}
fn write_class(dex: &Dex, class_def: &ClassDef) -> String {
    let mut w = SmaliWriter::new();
    w.write_str(".class ");
    write_access_flags(&mut w, class_def.access, FLAG_CLASS);
    w.write_type_idx(dex, class_def.class);
    w.write_char('\n');
    if let Some(s) = class_def.superclass {
        w.write_str(".super ");
        w.write_type_idx(dex, s);
        w.write_char('\n');
    }
    if let Some(source) = &class_def.source_file {
        w.write_str(".source ");
        w.write_quoted_string(source);
        w.write_char('\n');
    }
    if !class_def.interfaces.is_empty() {
        w.write_char('\n');
        w.write_str("# interfaces\n");
        for iface in &class_def.interfaces {
            w.write_str(".implements ");
            w.write_type_idx(dex, *iface);
            w.write_char('\n');
        }
    }
    if !class_def.annotations.is_empty() {
        w.write_str("\n\n");
        w.write_str("# annotations\n");
        write_annotations(&mut w, dex, &class_def.annotations);
    }
    let mut written_static_fields: Vec<String> = Vec::new();
    let mut written_instance_fields: Vec<String> = Vec::new();
    let mut written_direct_methods: Vec<String> = Vec::new();
    let cd = match &class_def.class_data {
        Some(cd) => cd,
        None => return w.buf,
    };
    if !cd.static_fields.is_empty() {
        w.write_str("\n\n");
        w.write_str("# static fields");
    }
    let fields_set_in_static_constructor = find_fields_set_in_static_constructor(dex, cd);
    for field in &cd.static_fields {
        w.write_char('\n');
        let field_string = short_field_descriptor(dex, field.field_idx as u16);
        if written_static_fields.contains(&field_string) {
            w.write_str("# duplicate field ignored\n");
        } else {
            written_static_fields.push(field_string.clone());
        }
        let set_in_static_constructor = fields_set_in_static_constructor.contains(&field_string);
        write_field(&mut w, dex, field, set_in_static_constructor);
    }
    if !cd.instance_fields.is_empty() {
        w.write_str("\n\n");
        w.write_str("# instance fields");
    }
    for field in &cd.instance_fields {
        w.write_char('\n');
        let field_string = short_field_descriptor(dex, field.field_idx as u16);
        if written_instance_fields.contains(&field_string) {
            w.write_str("# duplicate field ignored\n");
        } else {
            written_instance_fields.push(field_string.clone());
        }
        if written_static_fields.contains(&field_string) {
            w.write_str("# There is both a static and instance field with this signature.\n# You will need to rename one of these fields, including all references.\n",);
        }
        write_field(&mut w, dex, field, false);
    }
    if !cd.direct_methods.is_empty() {
        w.write_str("\n\n");
        w.write_str("# direct methods");
    }
    for method in &cd.direct_methods {
        w.write_char('\n');
        let method_string = short_method_descriptor(dex, method.method_idx as u16);
        written_direct_methods.push(method_string);
        write_method(&mut w, dex, method);
    }
    if !cd.virtual_methods.is_empty() {
        w.write_str("\n\n");
        w.write_str("# virtual methods");
    }
    for method in &cd.virtual_methods {
        w.write_char('\n');
        let method_string = short_method_descriptor(dex, method.method_idx as u16);
        if written_direct_methods.contains(&method_string) {
            w.write_str("# There is both a direct and virtual method with this signature.\n# You will need to rename one of these methods, including all references.\n",);
        }
        write_method(&mut w, dex, method);
    }
    w.buf
}
fn find_fields_set_in_static_constructor(dex: &Dex, cd: &ClassData) -> Vec<String> {
    let mut out = Vec::new();
    for method in &cd.direct_methods {
        if dex.string_or_empty(method_name(dex, method.method_idx as u16)) != "<clinit>" {
            continue;
        }
        if let Some(code) = &method.code {
            let insns =
                super::format::decode_instructions_for_version(&code.insns, dex.dex_version);
            for insn in &insns {
                let op = match opcode_for_version(insn.opcode, dex.dex_version) {
                    Some(o) => o,
                    None => continue,
                };
                if !matches!(
                    op.name,
                    "sput"
                        | "sput-boolean"
                        | "sput-byte"
                        | "sput-char"
                        | "sput-object"
                        | "sput-short"
                        | "sput-wide"
                ) {
                    continue;
                }
                if let InsnData::RegIndex { index, .. } = &insn.data {
                    out.push(short_field_descriptor(dex, *index));
                }
            }
        }
    }
    out
}
fn method_name(dex: &Dex, method_idx: u16) -> u32 {
    dex.method(method_idx).map(|m| m.name).unwrap_or(0)
}
fn short_field_descriptor(dex: &Dex, field_idx: u16) -> String {
    let mut w = SmaliWriter::new();
    w.write_short_field_descriptor(dex, field_idx);
    w.buf
}
fn short_method_descriptor(dex: &Dex, method_idx: u16) -> String {
    let mut w = SmaliWriter::new();
    w.write_short_method_descriptor(dex, method_idx);
    w.buf
}
fn write_field(w: &mut SmaliWriter, dex: &Dex, field: &DexField, set_in_static_constructor: bool) {
    let mut initial_value = field.initial_value.as_ref();
    let access = field.access;
    let is_static_final = (access & 0x8) != 0 && (access & 0x10) != 0;
    if set_in_static_constructor && is_static_final && initial_value.is_some() {
        if let Some(v) = initial_value {
            if !is_default_value(v) {
                w.write_str("# The value of this static final field might be set in the static constructor\n");
            } else {
                initial_value = None;
            }
        }
    }
    w.write_str(".field ");
    write_access_flags(w, field.access, FLAG_FIELD);
    if let Some(f) = dex.field(field.field_idx as u16) {
        w.write_simple_name_idx(dex, f.name);
        w.write_char(':');
        w.write_type_idx(dex, f.type_);
    }
    if let Some(v) = initial_value {
        w.write_str(" = ");
        w.write_encoded_value(dex, v);
    }
    w.write_char('\n');
    if !field.annotations.is_empty() {
        w.indent(4);
        write_annotations(w, dex, &field.annotations);
        w.deindent(4);
        w.write_str(".end field\n");
    }
}
fn is_default_value(v: &EncodedValue) -> bool {
    match v {
        EncodedValue::Null => true,
        EncodedValue::Boolean(false) => true,
        EncodedValue::Byte(0)
        | EncodedValue::Short(0)
        | EncodedValue::Int(0)
        | EncodedValue::Long(0) => true,
        EncodedValue::Char(0) => true,
        EncodedValue::Float(f) => *f == 0.0,
        EncodedValue::Double(d) => *d == 0.0,
        _ => false,
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
struct LabelKey {
    addr: u32,
    sort: i32,
    prefix: &'static str,
}
#[derive(Clone)]
struct Label {
    key: LabelKey,
    prefix: &'static str,
    sequence: usize,
}
enum MethodItem {
    Blank {
        addr: u32,
    },
    Instruction(usize),
    Label(usize),
    Catch {
        addr: u32,
        exception_type: Option<u16>,
        try_start: usize,
        try_end: usize,
        handler: usize,
    },
    Line {
        addr: u32,
        line: u32,
    },
    StartLocal {
        addr: u32,
        reg: u32,
        name: Option<String>,
        type_: Option<u16>,
        sig: Option<String>,
    },
    EndLocal {
        addr: u32,
        reg: u32,
        name: Option<String>,
        type_: Option<u16>,
        sig: Option<String>,
    },
    RestartLocal {
        addr: u32,
        reg: u32,
        name: Option<String>,
        type_: Option<u16>,
        sig: Option<String>,
    },
    PrologueEnd {
        addr: u32,
    },
    EpilogueBegin {
        addr: u32,
    },
    SetSourceFile {
        addr: u32,
        source: Option<String>,
    },
}
impl MethodItem {
    fn addr(&self) -> u32 {
        match self {
            MethodItem::Blank { addr } => *addr,
            MethodItem::Instruction(_) => 0,
            MethodItem::Label(_) => 0,
            MethodItem::Catch { addr, .. }
            | MethodItem::Line { addr, .. }
            | MethodItem::StartLocal { addr, .. }
            | MethodItem::EndLocal { addr, .. }
            | MethodItem::RestartLocal { addr, .. }
            | MethodItem::PrologueEnd { addr }
            | MethodItem::EpilogueBegin { addr }
            | MethodItem::SetSourceFile { addr, .. } => *addr,
        }
    }
    fn sort(&self) -> i64 {
        match self {
            MethodItem::Blank { .. } => i64::from(i32::MAX),
            MethodItem::Instruction(_) => 100,
            MethodItem::Label(_) => 0,
            MethodItem::Catch { .. } => 102,
            MethodItem::Line { .. } => -2,
            MethodItem::StartLocal { .. }
            | MethodItem::EndLocal { .. }
            | MethodItem::RestartLocal { .. } => -1,
            MethodItem::PrologueEnd { .. } | MethodItem::EpilogueBegin { .. } => -4,
            MethodItem::SetSourceFile { .. } => -3,
        }
    }
}
struct MethodContext<'a> {
    dex: &'a Dex,
    register_count: usize,
    parameter_register_count: usize,
    insns: &'a [Insn],
    effective_storage: Option<Vec<Insn>>,
    eff_addrs: Vec<u32>,
    insn_addr_map: Vec<(u32, usize)>,
    labels: Vec<Label>,
    label_index: HashMap<LabelKey, usize>,
    packed_map: Vec<(u32, u32)>,
    sparse_map: Vec<(u32, u32)>,
}
impl<'a> MethodContext<'a> {
    fn effective(&self) -> &[Insn] {
        self.effective_storage.as_deref().unwrap_or(self.insns)
    }
    fn param_base(&self) -> usize {
        self.register_count
            .saturating_sub(self.parameter_register_count)
    }
    fn intern_label(&mut self, addr: u32, sort: i32, prefix: &'static str) -> usize {
        let key = LabelKey { addr, sort, prefix };
        if let Some(&i) = self.label_index.get(&key) {
            return i;
        }
        let i = self.labels.len();
        self.labels.push(Label {
            key: key.clone(),
            prefix,
            sequence: 0,
        });
        self.label_index.insert(key, i);
        i
    }
    fn instruction_index_at_code_offset(&self, offset: u32) -> Option<usize> {
        self.insn_addr_map
            .iter()
            .find(|(a, _)| *a == offset)
            .map(|(_, i)| *i)
    }
    fn instruction_index_containing(&self, offset: u32) -> Option<usize> {
        let mut result = None;
        for (i, (a, _)) in self.insn_addr_map.iter().enumerate() {
            if *a > offset {
                break;
            }
            result = Some(i);
        }
        result
    }
    fn find_payload_offset(&self, target_offset: u32, payload_prefix: u16) -> Option<u32> {
        let idx = self.instruction_index_at_code_offset(target_offset)?;
        let insn = self.insns.get(idx)?;
        if insn.opcode == payload_prefix {
            return Some(target_offset);
        }
        if insn.opcode == 0x00 {
            if let Some(next) = self.insns.get(idx + 1) {
                if next.opcode == payload_prefix {
                    let addr = self.insn_addr_map.get(idx + 1).map(|(a, _)| *a)?;
                    return Some(addr);
                }
            }
        }
        None
    }
}
fn write_method(w: &mut SmaliWriter, dex: &Dex, method: &DexMethod) {
    let method_idx = method.method_idx as u16;
    let m = match dex.method(method_idx) {
        Some(m) => m,
        None => return,
    };
    let proto = match dex.proto(m.proto) {
        Some(p) => p,
        None => return,
    };
    let is_static = (method.access & 0x8) != 0;
    let mut parameter_register_count = 0usize;
    if !is_static {
        parameter_register_count += 1;
    }
    let param_types: &[u16] = &proto.params;
    for &pt in param_types {
        parameter_register_count += 1;
        if is_wide_type(dex.type_str(pt)) {
            parameter_register_count += 1;
        }
    }
    w.write_str(".method ");
    write_access_flags(w, method.access, FLAG_METHOD);
    w.write_method_name_idx(dex, m.name);
    w.write_char('(');
    for &pt in param_types {
        w.write_type_idx(dex, pt);
    }
    w.write_char(')');
    w.write_type_idx(dex, proto.return_type);
    w.write_char('\n');
    let code = match &method.code {
        Some(c) => c,
        None => {
            w.indent(4);
            write_params(w, dex, method, is_static, param_types);
            write_annotations(w, dex, &method.annotations);
            w.deindent(4);
            w.write_str(".end method\n");
            return;
        }
    };
    w.indent(4);
    w.write_str(".locals ");
    w.write_signed_int_as_dec(code.registers as i32 - parameter_register_count as i32);
    w.write_char('\n');
    write_params(w, dex, method, is_static, param_types);
    write_annotations(w, dex, &method.annotations);
    w.write_char('\n');
    let has_payload = code.insns_decoded.iter().any(|insn| {
        matches!(
            insn.data,
            InsnData::PackedSwitchPayload { .. } | InsnData::SparseSwitchPayload { .. }
        )
    });
    let insns_slice: &[Insn] = &code.insns_decoded;
    let mut ctx = MethodContext {
        dex,
        register_count: code.registers as usize,
        parameter_register_count,
        insns: insns_slice,
        effective_storage: if has_payload {
            Some(insns_slice.to_vec())
        } else {
            None
        },
        eff_addrs: Vec::new(),
        insn_addr_map: Vec::with_capacity(insns_slice.len()),
        labels: Vec::new(),
        label_index: HashMap::new(),
        packed_map: Vec::new(),
        sparse_map: Vec::new(),
    };
    let mut addr = 0u32;
    for (i, insn) in ctx.insns.iter().enumerate() {
        ctx.insn_addr_map.push((addr, i));
        addr += insn.code_units;
    }
    let code_size = addr;
    if has_payload {
        let mut end_offset = code_size;
        let mut i = 0usize;
        while i < ctx.insns.len() {
            let insn = &ctx.insns[i];
            let code_offset = ctx.insn_addr_map[i].0;
            let op_name = super::opcodes::opcode_for_version(insn.opcode, dex.dex_version)
                .map(|o| o.name)
                .unwrap_or("");
            if op_name == "packed-switch" {
                if let InsnData::RegBranch31 { offset, .. } = insn.data {
                    let raw_target = (code_offset as i64 + offset as i64) as u32;
                    if let Some(found) = ctx.find_payload_offset(raw_target, 0x0100) {
                        let target_offset = found;
                        if ctx.packed_map.iter().any(|(k, _)| *k == target_offset) {
                            let payload_idx = ctx
                                .insn_addr_map
                                .iter()
                                .find(|(a, _)| *a == target_offset)
                                .map(|(_, i)| *i)
                                .unwrap_or(0);
                            let payload = ctx.insns[payload_idx].clone();
                            let new_target = end_offset;
                            let new_insn = Insn {
                                opcode: insn.opcode,
                                code_units: insn.code_units,
                                data: InsnData::RegBranch31 {
                                    reg: match insn.data {
                                        InsnData::RegBranch31 { reg, .. } => reg,
                                        _ => 0,
                                    },
                                    offset: new_target as i32 - code_offset as i32,
                                },
                                original_opcode: None,
                            };
                            let effective = ctx.effective_storage.as_mut().unwrap();
                            effective[i] = new_insn;
                            end_offset += payload.code_units;
                            effective.push(payload.clone());
                            ctx.packed_map.push((new_target, code_offset));
                        } else {
                            ctx.packed_map.push((target_offset, code_offset));
                        }
                    }
                }
            } else if op_name == "sparse-switch" {
                if let InsnData::RegBranch31 { offset, .. } = insn.data {
                    let raw_target = (code_offset as i64 + offset as i64) as u32;
                    if let Some(found) = ctx.find_payload_offset(raw_target, 0x0200) {
                        let target_offset = found;
                        if ctx.sparse_map.iter().any(|(k, _)| *k == target_offset) {
                            let payload_idx = ctx
                                .insn_addr_map
                                .iter()
                                .find(|(a, _)| *a == target_offset)
                                .map(|(_, i)| *i)
                                .unwrap_or(0);
                            let payload = ctx.insns[payload_idx].clone();
                            let new_target = end_offset;
                            let new_insn = Insn {
                                opcode: insn.opcode,
                                code_units: insn.code_units,
                                data: InsnData::RegBranch31 {
                                    reg: match insn.data {
                                        InsnData::RegBranch31 { reg, .. } => reg,
                                        _ => 0,
                                    },
                                    offset: new_target as i32 - code_offset as i32,
                                },
                                original_opcode: None,
                            };
                            let effective = ctx.effective_storage.as_mut().unwrap();
                            effective[i] = new_insn;
                            end_offset += payload.code_units;
                            effective.push(payload.clone());
                            ctx.sparse_map.push((new_target, code_offset));
                        } else {
                            ctx.sparse_map.push((target_offset, code_offset));
                        }
                    }
                }
            }
            i += 1;
        }
    }
    let mut eff_addrs = Vec::with_capacity(ctx.effective().len());
    let mut a = 0u32;
    for insn in ctx.effective() {
        eff_addrs.push(a);
        a += insn.code_units;
    }
    ctx.eff_addrs = eff_addrs;
    let eff_len = ctx.effective().len();
    let mut items: Vec<MethodItem> = Vec::with_capacity(eff_len * 2 + code.debug.as_ref().map(|d| d.items.len()).unwrap_or(0) + code.tries.len() * 2 + 4);
    for idx in 0..eff_len {
        items.push(MethodItem::Instruction(idx));
        if idx != eff_len - 1 {
            items.push(MethodItem::Blank {
                addr: ctx.eff_addrs[idx],
            });
        }
    }
    for try_block in &code.tries {
        let start_address = try_block.start_addr;
        let end_address = start_address + try_block.insn_count as u32;
        if start_address >= code_size || end_address > code_size {
            continue;
        }
        let last_covered_addr =
            match ctx.instruction_index_containing(end_address.saturating_sub(1)) {
                Some(idx) => ctx.insn_addr_map[idx].0,
                None => continue,
            };
        for handler in &try_block.handlers {
            let try_start = ctx.intern_label(start_address, 0, "try_start_");
            let try_end = ctx.intern_label(last_covered_addr, 101, "try_end_");
            let handler_label = match handler.exception_type {
                None => ctx.intern_label(handler.handler_addr, 0, "catchall_"),
                Some(_) => ctx.intern_label(handler.handler_addr, 0, "catch_"),
            };
            items.push(MethodItem::Catch {
                addr: last_covered_addr,
                exception_type: handler.exception_type,
                try_start,
                try_end,
                handler: handler_label,
            });
        }
    }
    if let Some(debug) = &code.debug {
        for item in &debug.items {
            match item {
                DebugItem::LineNumber { code_address, line } => items.push(MethodItem::Line {
                    addr: *code_address,
                    line: *line as u32,
                }),
                DebugItem::StartLocal {
                    code_address,
                    register,
                    name,
                    type_,
                    signature,
                } => items.push(MethodItem::StartLocal {
                    addr: *code_address,
                    reg: *register,
                    name: name.clone(),
                    type_: *type_,
                    sig: signature.clone(),
                }),
                DebugItem::EndLocal {
                    code_address,
                    register,
                    name,
                    type_,
                    signature,
                } => items.push(MethodItem::EndLocal {
                    addr: *code_address,
                    reg: *register,
                    name: name.clone(),
                    type_: *type_,
                    sig: signature.clone(),
                }),
                DebugItem::RestartLocal {
                    code_address,
                    register,
                    name,
                    type_,
                    signature,
                } => items.push(MethodItem::RestartLocal {
                    addr: *code_address,
                    reg: *register,
                    name: name.clone(),
                    type_: *type_,
                    sig: signature.clone(),
                }),
                DebugItem::PrologueEnd { code_address } => items.push(MethodItem::PrologueEnd {
                    addr: *code_address,
                }),
                DebugItem::EpilogueBegin { code_address } => {
                    items.push(MethodItem::EpilogueBegin {
                        addr: *code_address,
                    })
                }
                DebugItem::SetSourceFile {
                    code_address,
                    source_file,
                } => items.push(MethodItem::SetSourceFile {
                    addr: *code_address,
                    source: source_file.clone(),
                }),
            }
        }
    }
    for idx in 0..ctx.effective().len() {
        let insn = &ctx.effective()[idx];
        let code_addr = ctx.eff_addrs[idx];
        let op = opcode_for_version(insn.opcode, ctx.dex.dex_version);
        let data = &insn.data;
        match data {
            InsnData::Goto8 { .. } | InsnData::Goto16 { .. } | InsnData::Goto32 { .. } => {
                if let Some(op) = op {
                    if matches!(op.format, FMT_FORMAT10T | FMT_FORMAT20T | FMT_FORMAT30T) {
                        let target = (code_addr as i64
                            + match data {
                                InsnData::Goto8 { offset } => *offset as i64,
                                InsnData::Goto16 { offset } => *offset as i64,
                                InsnData::Goto32 { offset } => *offset as i64,
                                _ => 0,
                            }) as u32;
                        ctx.intern_label(target, 0, "goto_");
                    }
                }
            }
            InsnData::RegBranch { offset, .. } | InsnData::RegBranch21 { offset, .. } => {
                let target = (code_addr as i64 + *offset as i64) as u32;
                ctx.intern_label(target, 0, "cond_");
            }
            InsnData::RegBranch31 { offset, .. } => {
                if let Some(op) = op {
                    let prefix = if op.name == "fill-array-data" {
                        "array_"
                    } else if op.name == "packed-switch" {
                        "pswitch_data_"
                    } else {
                        "sswitch_data_"
                    };
                    let target = (code_addr as i64 + *offset as i64) as u32;
                    ctx.intern_label(target, 0, prefix);
                }
            }
            _ => {}
        }
    }
    for idx in 0..ctx.effective().len() {
        let code_addr = ctx.eff_addrs[idx];
        let payload_targets: Option<(Vec<i32>, bool)> = match &ctx.effective()[idx].data {
            InsnData::PackedSwitchPayload { targets, .. } => Some((targets.clone(), true)),
            InsnData::SparseSwitchPayload { targets, .. } => Some((targets.clone(), false)),
            _ => None,
        };
        if let Some((targets, packed)) = payload_targets {
            let base = if packed {
                ctx.packed_map
                    .iter()
                    .find(|(k, _)| *k == code_addr)
                    .map(|(_, v)| *v)
            } else {
                ctx.sparse_map
                    .iter()
                    .find(|(k, _)| *k == code_addr)
                    .map(|(_, v)| *v)
            }
            .unwrap_or(u32::MAX);
            if base != u32::MAX {
                let prefix = if packed { "pswitch_" } else { "sswitch_" };
                for t in targets {
                    let target = (base as i64 + t as i64) as u32;
                    ctx.intern_label(target, 0, static_prefix(prefix));
                }
            }
        }
    }
    let label_count = ctx.labels.len();
    for i in 0..label_count {
        items.push(MethodItem::Label(i));
    }
    let mut sorted_labels: Vec<usize> = (0..ctx.labels.len()).collect();
    sorted_labels.sort_by(|&a, &b| {
        let la = &ctx.labels[a];
        let lb = &ctx.labels[b];
        la.key
            .addr
            .cmp(&lb.key.addr)
            .then(la.key.sort.cmp(&lb.key.sort))
            .then(la.prefix.cmp(lb.prefix))
    });
    let mut next_seq: HashMap<&'static str, usize> = HashMap::new();
    for &li in &sorted_labels {
        let prefix = ctx.labels[li].prefix;
        let seq = next_seq.entry(prefix).or_insert(0);
        ctx.labels[li].sequence = *seq;
        *seq += 1;
    }
    let labels = &ctx.labels;
    let eff_addrs = &ctx.eff_addrs;
    items.sort_by(|a, b| {
        let addr_a = match a {
            MethodItem::Instruction(i) => eff_addrs[*i],
            MethodItem::Label(i) => labels[*i].key.addr,
            other => other.addr(),
        };
        let addr_b = match b {
            MethodItem::Instruction(i) => eff_addrs[*i],
            MethodItem::Label(i) => labels[*i].key.addr,
            other => other.addr(),
        };
        let sort_a = match a {
            MethodItem::Label(i) => labels[*i].key.sort as i64,
            other => other.sort(),
        };
        let sort_b = match b {
            MethodItem::Label(i) => labels[*i].key.sort as i64,
            other => other.sort(),
        };
        addr_a
            .cmp(&addr_b)
            .then(sort_a.cmp(&sort_b))
            .then_with(|| match (a, b) {
                (MethodItem::Label(x), MethodItem::Label(y)) => {
                    labels[*x].prefix.cmp(labels[*y].prefix)
                }
                _ => std::cmp::Ordering::Equal,
            })
    });
    for item in &items {
        let wrote = write_item(w, &ctx, item);
        if wrote {
            w.write_char('\n');
        }
    }
    w.deindent(4);
    w.write_str(".end method\n");
}
fn write_params(
    w: &mut SmaliWriter,
    dex: &Dex,
    method: &DexMethod,
    is_static: bool,
    param_types: &[u16],
) {
    let mut register_number = if is_static { 0 } else { 1 };
    let debug = method.code.as_ref().and_then(|c| c.debug.as_ref());
    for (i, &pt) in param_types.iter().enumerate() {
        let parameter_type = dex.type_str(pt);
        let parameter_name: Option<&str> =
            debug.and_then(|d| d.param_names.get(i).and_then(|n| n.as_deref()));
        let annotations: &[Annotation] = method
            .param_annotations
            .get(i)
            .map(|a| a.as_slice())
            .unwrap_or(&[]);
        if parameter_name.is_some() || !annotations.is_empty() {
            w.write_str(".param p");
            w.write_signed_int_as_dec(register_number);
            if let Some(name) = parameter_name {
                w.write_str(", ");
                w.write_quoted_string(name);
            }
            w.write_str("    # ");
            w.write_type_idx(dex, pt);
            w.write_char('\n');
            if !annotations.is_empty() {
                w.indent(4);
                write_annotations(w, dex, annotations);
                w.deindent(4);
                w.write_str(".end param\n");
            }
        }
        register_number += 1;
        if is_wide_type(parameter_type) {
            register_number += 1;
        }
    }
}
fn write_item(w: &mut SmaliWriter, ctx: &MethodContext, item: &MethodItem) -> bool {
    let dex = ctx.dex;
    match item {
        MethodItem::Blank { .. } => true,
        MethodItem::Label(i) => {
            let label = &ctx.labels[*i];
            w.write_char(':');
            w.write_str(label.prefix);
            w.write_unsigned_long_as_hex(label.sequence as u64);
            true
        }
        MethodItem::Catch {
            exception_type,
            try_start,
            try_end,
            handler,
            ..
        } => {
            let try_start = &ctx.labels[*try_start];
            let try_end = &ctx.labels[*try_end];
            let handler = &ctx.labels[*handler];
            match exception_type {
                None => w.write_str(".catchall"),
                Some(t) => {
                    w.write_str(".catch ");
                    w.write_type_idx(dex, *t);
                }
            }
            w.write_str(" {:");
            w.write_str(try_start.prefix);
            w.write_unsigned_long_as_hex(try_start.sequence as u64);
            w.write_str(" .. :");
            w.write_str(try_end.prefix);
            w.write_unsigned_long_as_hex(try_end.sequence as u64);
            w.write_str("} :");
            w.write_str(handler.prefix);
            w.write_unsigned_long_as_hex(handler.sequence as u64);
            true
        }
        MethodItem::Line { line, .. } => {
            w.write_str(".line ");
            w.write_unsigned_int_as_dec(*line);
            true
        }
        MethodItem::StartLocal {
            reg,
            name,
            type_,
            sig,
            ..
        } => {
            w.write_str(".local ");
            write_register(w, ctx, *reg);
            if name.is_some() || type_.is_some() || sig.is_some() {
                w.write_str(", ");
                write_local(w, dex, name, *type_, sig);
            }
            true
        }
        MethodItem::EndLocal {
            reg,
            name,
            type_,
            sig,
            ..
        } => {
            w.write_str(".end local ");
            write_register(w, ctx, *reg);
            if name.is_some() || type_.is_some() || sig.is_some() {
                w.write_str("    # ");
                write_local(w, dex, name, *type_, sig);
            }
            true
        }
        MethodItem::RestartLocal {
            reg,
            name,
            type_,
            sig,
            ..
        } => {
            w.write_str(".restart local ");
            write_register(w, ctx, *reg);
            if name.is_some() || type_.is_some() || sig.is_some() {
                w.write_str("    # ");
                write_local(w, dex, name, *type_, sig);
            }
            true
        }
        MethodItem::PrologueEnd { .. } => {
            w.write_str(".prologue");
            true
        }
        MethodItem::EpilogueBegin { .. } => {
            w.write_str(".prologue");
            true
        }
        MethodItem::SetSourceFile { source, .. } => {
            w.write_str(".source");
            if let Some(s) = source {
                w.write_char(' ');
                w.write_quoted_string(s);
            }
            true
        }
        MethodItem::Instruction(idx) => {
            write_instruction(w, ctx, *idx);
            true
        }
    }
}
fn write_local(
    w: &mut SmaliWriter,
    dex: &Dex,
    name: &Option<String>,
    type_: Option<u16>,
    sig: &Option<String>,
) {
    match name {
        Some(n) => w.write_quoted_string(n),
        None => w.write_str("null"),
    }
    w.write_char(':');
    match type_ {
        Some(t) => w.write_type_idx(dex, t),
        None => w.write_type("V"),
    }
    if let Some(s) = sig {
        w.write_str(", ");
        w.write_quoted_string(s);
    }
}
fn write_register(w: &mut SmaliWriter, ctx: &MethodContext, reg: u32) {
    let param_base = ctx.param_base();
    if (reg as usize) >= param_base {
        w.write_char('p');
        w.write_signed_int_as_dec(reg as i32 - param_base as i32);
    } else {
        w.write_char('v');
        w.write_signed_int_as_dec(reg as i32);
    }
}
fn write_invoke_registers(w: &mut SmaliWriter, ctx: &MethodContext, regs: &[u8], count: u8) {
    w.write_char('{');
    if (1..=5).contains(&count) {
        for i in 0..count as usize {
            if i > 0 {
                w.write_str(", ");
            }
            write_register(w, ctx, regs[i] as u32);
        }
    }
    w.write_char('}');
}
fn write_invoke_range_registers(w: &mut SmaliWriter, ctx: &MethodContext, start: u16, count: u16) {
    if count == 0 {
        w.write_str("{}");
    } else {
        let last = start as i64 + count as i64 - 1;
        let param_base = ctx.param_base();
        if (start as usize) >= param_base {
            w.write_str("{p");
            let base = param_base as i64;
            w.write_signed_int_as_dec((start as i64 - base) as i32);
            w.write_str(" .. p");
            w.write_signed_int_as_dec((last - base) as i32);
            w.write_char('}');
        } else {
            w.write_str("{v");
            w.write_signed_int_as_dec(start as i32);
            w.write_str(" .. v");
            w.write_signed_int_as_dec(last as i32);
            w.write_char('}');
        }
    }
}
fn write_instruction(w: &mut SmaliWriter, ctx: &MethodContext, idx: usize) {
    let dex = ctx.dex;
    let insn = &ctx.effective()[idx];
    let code_addr = ctx.eff_addrs[idx];
    let op = match opcode_for_version(insn.opcode, dex.dex_version) {
        Some(o) => o,
        None => {
            w.write_str(&format!(
                "#unknown opcode: 0x{:x}\nnop",
                insn.original_opcode.unwrap_or(insn.opcode)
            ));
            return;
        }
    };
    let mut comment_out = false;
    if let InsnData::RegBranch31 { offset, .. } = &insn.data {
        let valid = match op.name {
            "packed-switch" => {
                let raw = (code_addr as i64 + *offset as i64) as u32;
                ctx.find_payload_offset(raw, 0x0100)
                    .map(|found| ctx.packed_map.iter().any(|(k, _)| *k == found))
                    .unwrap_or(false)
            }
            "sparse-switch" => {
                let raw = (code_addr as i64 + *offset as i64) as u32;
                ctx.find_payload_offset(raw, 0x0200)
                    .map(|found| ctx.sparse_map.iter().any(|(k, _)| *k == found))
                    .unwrap_or(false)
            }
            "fill-array-data" => {
                let target = (code_addr as i64 + *offset as i64) as u32;
                ctx.find_payload_offset(target, 0x0300).is_some()
            }
            _ => true,
        };
        if !valid {
            w.write_str("#invalid payload reference\n");
            comment_out = true;
        }
    }
    if odex_only(op) {
        w.write_str("#disallowed odex opcode\n");
        comment_out = true;
    }
    if comment_out {
        w.write_char('#');
    }
    match op.format {
        FMT_FORMAT10T | FMT_FORMAT20T | FMT_FORMAT30T => {
            w.write_str(op.name);
            w.write_char(' ');
            let target = (code_addr as i64
                + match &insn.data {
                    InsnData::Goto8 { offset } => *offset as i64,
                    InsnData::Goto16 { offset } => *offset as i64,
                    InsnData::Goto32 { offset } => *offset as i64,
                    _ => 0,
                }) as u32;
            write_label_ref(w, ctx, target, 0, "goto_");
        }
        FMT_FORMAT10X => {
            w.write_str(op.name);
        }
        FMT_FORMAT11N => {
            if let InsnData::RegLit4 { reg, literal } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *reg as u32);
                w.write_str(", ");
                w.write_signed_int_or_long_to(*literal as i64);
            }
        }
        FMT_FORMAT11X => {
            if let InsnData::Reg11 { reg } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *reg as u32);
            }
        }
        FMT_FORMAT12X => {
            if let InsnData::Reg2Nib { a, b } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *a as u32);
                w.write_str(", ");
                write_register(w, ctx, *b as u32);
            }
        }
        FMT_FORMAT21C | FMT_FORMAT31C => {
            w.write_str(op.name);
            w.write_char(' ');
            match &insn.data {
                InsnData::RegIndex { reg, index } => {
                    write_register(w, ctx, *reg as u32);
                    w.write_str(", ");
                    write_reference(w, dex, op, *index as u32);
                }
                InsnData::RegIndex32 { reg, index } => {
                    write_register(w, ctx, *reg as u32);
                    w.write_str(", ");
                    write_reference(w, dex, op, *index as u32);
                }
                _ => {}
            }
        }
        FMT_FORMAT21IH | FMT_FORMAT21LH | FMT_FORMAT21S | FMT_FORMAT31I | FMT_FORMAT51L => {
            w.write_str(op.name);
            w.write_char(' ');
            let (reg, literal): (u32, i64) = match (&insn.data, op.format) {
                (InsnData::RegLit16 { a, b }, _) => (*a as u32, *b as i64),
                (InsnData::RegLitHigh { reg, literal }, FMT_FORMAT21IH) => {
                    (*reg as u32, (*literal as i64) << 16)
                }
                (InsnData::RegLitHigh { reg, literal }, FMT_FORMAT21LH) => {
                    (*reg as u32, (*literal as i64) << 48)
                }
                (InsnData::RegLitHigh { reg, literal }, _) => (*reg as u32, *literal as i64),
                (InsnData::RegLit { reg, literal }, _) => (*reg as u32, *literal as i64),
                (InsnData::RegLit64 { reg, literal }, _) => (*reg as u32, *literal),
                (InsnData::RegLit4 { reg, literal }, _) => (*reg as u32, *literal as i64),
                _ => (0, 0),
            };
            write_register(w, ctx, reg);
            w.write_str(", ");
            w.write_signed_int_or_long_to(literal);
            if (op.flags & SETS_WIDE_REGISTER) != 0 {
                write_comment_if_likely_double(w, literal);
            } else {
                write_comment_if_likely_float(w, literal as i32);
            }
        }
        FMT_FORMAT21T | FMT_FORMAT31T => {
            w.write_str(op.name);
            w.write_char(' ');
            match &insn.data {
                InsnData::RegBranch21 { reg, offset } => {
                    write_register(w, ctx, *reg as u32);
                    w.write_str(", ");
                    let target = (code_addr as i64 + *offset as i64) as u32;
                    write_label_ref(w, ctx, target, 0, "cond_");
                }
                InsnData::RegBranch31 { reg, offset } => {
                    write_register(w, ctx, *reg as u32);
                    w.write_str(", ");
                    let prefix = if op.name == "fill-array-data" {
                        "array_"
                    } else if op.name == "packed-switch" {
                        "pswitch_data_"
                    } else {
                        "sswitch_data_"
                    };
                    let target = (code_addr as i64 + *offset as i64) as u32;
                    write_label_ref(w, ctx, target, 0, prefix);
                }
                _ => {}
            }
        }
        FMT_FORMAT22B | FMT_FORMAT22S => {
            w.write_str(op.name);
            w.write_char(' ');
            if let InsnData::Reg2Nib2 { a, b, literal } = &insn.data {
                write_register(w, ctx, *a as u32);
                w.write_str(", ");
                write_register(w, ctx, *b as u32);
                w.write_str(", ");
                w.write_signed_int_or_long_to(*literal as i64);
            }
        }
        FMT_FORMAT22C | FMT_FORMAT22CS => {
            if let InsnData::RegIndex2Nib { a, b, index } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *a as u32);
                w.write_str(", ");
                write_register(w, ctx, *b as u32);
                w.write_str(", ");
                if op.format == FMT_FORMAT22CS {
                    w.write_str(&format!("field@0x{:x}", index));
                } else {
                    write_reference(w, dex, op, *index as u32);
                }
            }
        }
        FMT_FORMAT22T => {
            if let InsnData::RegBranch { a, b, offset } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *a as u32);
                w.write_str(", ");
                write_register(w, ctx, *b as u32);
                w.write_str(", ");
                let target = (code_addr as i64 + *offset as i64) as u32;
                write_label_ref(w, ctx, target, 0, "cond_");
            }
        }
        FMT_FORMAT22X | FMT_FORMAT32X => {
            if let InsnData::Reg2Full { a, b } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *a as u32);
                w.write_str(", ");
                write_register(w, ctx, *b as u32);
            }
        }
        FMT_FORMAT23X => {
            if let InsnData::Reg3 { a, b, c } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_register(w, ctx, *a as u32);
                w.write_str(", ");
                write_register(w, ctx, *b as u32);
                w.write_str(", ");
                write_register(w, ctx, *c as u32);
            }
        }
        FMT_FORMAT35C | FMT_FORMAT35MI | FMT_FORMAT35MS => {
            if let InsnData::Invoke35 { count, regs, index } = &insn.data {
                w.write_str(op.name);
                w.write_char(' ');
                write_invoke_registers(w, ctx, regs, *count);
                w.write_str(", ");
                if op.format == FMT_FORMAT35MI {
                    w.write_str(&format!("inline@{}", index));
                } else if op.format == FMT_FORMAT35MS {
                    w.write_str(&format!("vtable@{}", index));
                } else {
                    write_reference(w, dex, op, *index as u32);
                }
            }
        }
        FMT_FORMAT3RC | FMT_FORMAT3RMI | FMT_FORMAT3RMS => {
            if let InsnData::InvokeRange {
                count,
                start,
                index,
            } = &insn.data
            {
                w.write_str(op.name);
                w.write_char(' ');
                write_invoke_range_registers(w, ctx, *start, *count);
                w.write_str(", ");
                if op.format == FMT_FORMAT3RMI {
                    w.write_str(&format!("inline@{}", index));
                } else if op.format == FMT_FORMAT3RMS {
                    w.write_str(&format!("vtable@{}", index));
                } else {
                    write_reference(w, dex, op, *index as u32);
                }
            }
        }
        FMT_FORMAT45CC => {
            if let InsnData::Invoke45 {
                count,
                regs,
                index,
                index2,
            } = &insn.data
            {
                w.write_str(op.name);
                w.write_char(' ');
                write_invoke_registers(w, ctx, regs, *count);
                w.write_str(", ");
                write_reference(w, dex, op, *index as u32);
                w.write_str(", ");
                w.write_method_proto_descriptor(dex, *index2);
            }
        }
        FMT_FORMAT4RCC => {
            if let InsnData::InvokeRangeD {
                count,
                start,
                index,
                index2,
            } = &insn.data
            {
                w.write_str(op.name);
                w.write_char(' ');
                write_invoke_range_registers(w, ctx, *start, *count);
                w.write_str(", ");
                write_reference(w, dex, op, *index as u32);
                w.write_str(", ");
                w.write_method_proto_descriptor(dex, *index2);
            }
        }
        FMT_PACKEDSWITCHPAYLOAD => {
            if let InsnData::PackedSwitchPayload { first_key, targets } = &insn.data {
                let base = ctx
                    .packed_map
                    .iter()
                    .find(|(k, _)| *k == code_addr)
                    .map(|(_, v)| *v)
                    .unwrap_or(u32::MAX);
                let commented = base == u32::MAX;
                if commented {
                    w.write_str("#");
                }
                w.write_str(".packed-switch ");
                write_encoded_int(w, *first_key);
                w.indent(4);
                w.write_char('\n');
                for t in targets {
                    if base != u32::MAX {
                        let target = (base as i64 + *t as i64) as u32;
                        write_label_ref(w, ctx, target, 0, "pswitch_");
                    } else {
                        if *t >= 0 {
                            w.write_char('+');
                        }
                        w.write_signed_int_as_dec(*t);
                    }
                    w.write_char('\n');
                }
                w.deindent(4);
                w.write_str(".end packed-switch");
            }
        }
        FMT_SPARSESWITCHPAYLOAD => {
            if let InsnData::SparseSwitchPayload { keys, targets } = &insn.data {
                let base = ctx
                    .sparse_map
                    .iter()
                    .find(|(k, _)| *k == code_addr)
                    .map(|(_, v)| *v)
                    .unwrap_or(u32::MAX);
                let commented = base == u32::MAX;
                if commented {
                    w.write_str("#");
                }
                w.write_str(".sparse-switch\n");
                w.indent(4);
                for (k, t) in keys.iter().zip(targets.iter()) {
                    write_encoded_int(w, *k);
                    w.write_str(" -> ");
                    if base != u32::MAX {
                        let target = (base as i64 + *t as i64) as u32;
                        write_label_ref(w, ctx, target, 0, "sswitch_");
                    } else {
                        if *t >= 0 {
                            w.write_char('+');
                        }
                        w.write_signed_int_as_dec(*t);
                    }
                    w.write_char('\n');
                }
                w.deindent(4);
                w.write_str(".end sparse-switch");
            }
        }
        FMT_ARRAYPAYLOAD => {
            if let InsnData::ArrayPayload {
                element_width,
                elements,
            } = &insn.data
            {
                w.write_str(".array-data ");
                w.write_signed_int_as_dec(*element_width as i32);
                w.write_char('\n');
                w.indent(4);
                let suffix = match element_width {
                    1 => "t",
                    2 => "s",
                    _ => "",
                };
                let n = elements.len() / (*element_width as usize).max(1);
                for i in 0..n {
                    let off = i * *element_width as usize;
                    let value: i64 = read_element(elements, off, *element_width as usize);
                    w.write_signed_int_or_long_to(value);
                    w.write_str(suffix);
                    if *element_width == 8 {
                        write_comment_if_likely_double(w, value);
                    } else if *element_width == 4 {
                        write_comment_if_likely_float(w, value as i32);
                    }
                    w.write_str("\n");
                }
                w.deindent(4);
                w.write_str(".end array-data");
            }
        }
        FMT_FORMAT20BC => {
            if let InsnData::Reg2Nib2 { a, literal, .. } = &insn.data {
                let index = *literal as u16;
                let verification_error = verification_error_name(*a);
                w.write_str(op.name);
                w.write_char(' ');
                w.write_str(verification_error);
                w.write_str(", ");
                write_reference(w, dex, op, index as u32);
            }
        }
        _ => {
            w.write_str(op.name);
        }
    }
    if comment_out {
        w.write_str("\nnop");
    }
}
fn write_encoded_int(w: &mut SmaliWriter, value: i32) {
    if value < 0 {
        w.write_str("-0x");
        let mag = (value as i128).unsigned_abs() as u64;
        w.write_unsigned_long_as_hex(mag);
    } else {
        w.write_str("0x");
        w.write_unsigned_long_as_hex(value as u64);
    }
}
fn read_element(elements: &[u8], off: usize, width: usize) -> i64 {
    let mut v: u64 = 0;
    for i in 0..width {
        if off + i < elements.len() {
            v |= (elements[off + i] as u64) << (8 * i);
        }
    }
    let shift = 64 - 8 * width;
    ((v << shift) as i64) >> shift
}
fn write_label_ref(w: &mut SmaliWriter, ctx: &MethodContext, addr: u32, sort: i32, prefix: &str) {
    if let Some(&li) = ctx.label_index.get(&LabelKey {
        addr,
        sort,
        prefix: static_prefix(prefix),
    }) {
        let label = &ctx.labels[li];
        w.write_char(':');
        w.write_str(label.prefix);
        w.write_unsigned_long_as_hex(label.sequence as u64);
    } else {
        w.write_char(':');
        w.write_str(prefix);
        w.write_unsigned_long_as_hex(addr as u64);
    }
}
fn static_prefix(prefix: &str) -> &'static str {
    match prefix {
        "goto_" => "goto_",
        "cond_" => "cond_",
        "array_" => "array_",
        "pswitch_data_" => "pswitch_data_",
        "sswitch_data_" => "sswitch_data_",
        "pswitch_" => "pswitch_",
        "sswitch_" => "sswitch_",
        "try_start_" => "try_start_",
        "try_end_" => "try_end_",
        "catch_" => "catch_",
        "catchall_" => "catchall_",
        _ => "label_",
    }
}
fn write_reference(w: &mut SmaliWriter, dex: &Dex, op: &OpcodeInfo, index: u32) {
    use super::opcodes::RefKind::*;
    match op.reference {
        String => w.write_quoted_dex_string(dex, index),
        Type => w.write_type_idx(dex, index as u16),
        Field => w.write_field_descriptor(dex, index as u16),
        Method => w.write_method_descriptor(dex, index as u16),
        MethodProto => w.write_method_proto_descriptor(dex, index as u16),
        CallSite => w.write_call_site(dex, index as u16),
        MethodHandle => w.write_method_handle(dex, index as u16),
        None => {
            w.write_str(&index.to_string());
        }
    }
}
fn verification_error_name(v: u8) -> &'static str {
    match v {
        0x00 => "generic-error",
        0x01 => "no-class",
        0x02 => "no-field",
        0x03 => "no-method",
        0x04 => "class-change",
        0x05 => "format",
        0x06 => "exact",
        _ => "generic-error",
    }
}
fn write_comment_if_likely_float(w: &mut SmaliWriter, val: i32) {
    if is_likely_float(val) {
        w.write_str("    # ");
        let fval = f32::from_bits(val as u32);
        if fval.is_infinite() {
            w.write_str(if fval > 0.0 {
                "Float.POSITIVE_INFINITY"
            } else {
                "Float.NEGATIVE_INFINITY"
            });
        } else if fval.is_nan() {
            w.write_str("Float.NaN");
        } else if val == f32::MAX.to_bits() as i32 {
            w.write_str("Float.MAX_VALUE");
        } else if fval == std::f32::consts::PI {
            w.write_str("(float)Math.PI");
        } else if fval == std::f32::consts::E {
            w.write_str("(float)Math.E");
        } else {
            w.write_str(&super::res::java_float_to_string(fval));
            w.write_char('f');
        }
    }
}
fn write_comment_if_likely_double(w: &mut SmaliWriter, val: i64) {
    if is_likely_double(val) {
        w.write_str("    # ");
        let dval = f64::from_bits(val as u64);
        if dval.is_infinite() {
            w.write_str(if dval > 0.0 {
                "Double.POSITIVE_INFINITY"
            } else {
                "Double.NEGATIVE_INFINITY"
            });
        } else if dval.is_nan() {
            w.write_str("Double.NaN");
        } else if val == f64::MAX.to_bits() as i64 {
            w.write_str("Double.MAX_VALUE");
        } else if dval == std::f64::consts::PI {
            w.write_str("Math.PI");
        } else if dval == std::f64::consts::E {
            w.write_str("Math.E");
        } else {
            w.write_str(&super::res::java_double_to_string(dval));
        }
    }
}
fn strip_imprecision(s: &str) -> String {
    let decimal_point = s.find('.').map(|i| i as i64).unwrap_or(-1);
    let exponent = s.find('E').map(|i| i as i64).unwrap_or(-1);
    if let Some(zeros) = s.find("000") {
        if zeros as i64 > decimal_point && (zeros as i64) < exponent {
            return format!("{}{}", &s[..zeros], &s[exponent as usize..]);
        }
    }
    if let Some(nines) = s.find("999") {
        if nines as i64 > decimal_point && (nines as i64) < exponent {
            return format!("{}{}", &s[..nines], &s[exponent as usize..]);
        }
    }
    s.to_string()
}
fn is_likely_float(value: i32) -> bool {
    let canonical_nan = f32::NAN.to_bits() as i32;
    let max_float = f32::MAX.to_bits() as i32;
    let pi_float = (std::f32::consts::PI as f32).to_bits() as i32;
    let e_float = (std::f32::consts::E as f32).to_bits() as i32;
    if value == canonical_nan || value == max_float || value == pi_float || value == e_float {
        return true;
    }
    if value == i32::MAX || value == i32::MIN {
        return false;
    }
    let package_id = value >> 24;
    let resource_type = (value >> 16) & 0xff;
    let resource_id = value & 0xffff;
    if (package_id == 0x7f || package_id == 1) && resource_type < 0x1f && resource_id < 0xfff {
        return false;
    }
    let float_value = f32::from_bits(value as u32);
    if float_value.is_nan() {
        return false;
    }
    let as_int = sci_notation_int(value as i64);
    let as_float = strip_imprecision(&sci_notation_float(float_value));
    as_float.len() < as_int.len()
}
fn is_likely_double(value: i64) -> bool {
    let canonical_nan = f64::NAN.to_bits() as i64;
    let max_double = f64::MAX.to_bits() as i64;
    let pi_double = std::f64::consts::PI.to_bits() as i64;
    let e_double = std::f64::consts::E.to_bits() as i64;
    if value == canonical_nan || value == max_double || value == pi_double || value == e_double {
        return true;
    }
    if value == i64::MAX || value == i64::MIN {
        return false;
    }
    let double_value = f64::from_bits(value as u64);
    if double_value.is_nan() {
        return false;
    }
    let as_long = sci_notation_int(value);
    let as_double = strip_imprecision(&sci_notation_double(double_value));
    as_double.len() < as_long.len()
}
fn sci_notation_int(value: i64) -> String {
    if value == 0 {
        return "0E0".to_string();
    }
    let neg = value < 0;
    let mag = (value as i128).unsigned_abs();
    let mut digits = mag.to_string();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let exp = digits.len() as i32 - 1;
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push_str(&digits[..1]);
    if digits.len() > 1 {
        out.push('.');
        out.push_str(&digits[1..]);
    }
    out.push('E');
    out.push_str(&exp.to_string());
    out
}
fn sci_notation_float(value: f32) -> String {
    if value == 0.0 {
        return "0E0".to_string();
    }
    if value.is_infinite() {
        return "\u{221E}".to_string();
    }
    if value.is_nan() {
        return "\u{FFFD}".to_string();
    }
    let s = format!("{:e}", (value.abs()) as f64);
    format_sci(&s, value < 0.0)
}
fn sci_notation_double(value: f64) -> String {
    if value == 0.0 {
        return "0E0".to_string();
    }
    if value.is_infinite() {
        return "\u{221E}".to_string();
    }
    if value.is_nan() {
        return "\u{FFFD}".to_string();
    }
    let s = format!("{:e}", value.abs());
    format_sci(&s, value < 0.0)
}
fn format_sci(sci: &str, neg: bool) -> String {
    let (mant, exp) = sci.split_once('e').unwrap();
    let mut m = mant.to_string();
    if m.contains('.') {
        while m.ends_with('0') {
            m.pop();
        }
        if m.ends_with('.') {
            m.pop();
        }
    }
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push_str(&m);
    out.push('E');
    out.push_str(exp.trim_start_matches('+'));
    out
}
