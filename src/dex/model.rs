#[derive(Debug, Clone)]
pub struct ProtoId {
    pub shorty: u32,
    pub return_type: u16,
    pub params: Vec<u16>,
}
#[derive(Debug, Clone, Copy)]
pub struct FieldId {
    pub class: u16,
    pub type_: u16,
    pub name: u32,
}
#[derive(Debug, Clone, Copy)]
pub struct MethodId {
    pub class: u16,
    pub proto: u16,
    pub name: u32,
}
#[derive(Debug, Clone, Copy)]
pub struct MethodHandle {
    pub kind: u16,
    pub is_field: bool,
    pub field_or_method: u16,
}
#[derive(Debug, Clone)]
pub struct CallSite {
    pub name: String,
    pub method_name: String,
    pub proto: u16,
    pub method_handle: u16,
    pub extra_args: Vec<EncodedValue>,
}
#[derive(Debug, Clone)]
pub struct ClassDef {
    pub class: u16,
    pub access: u32,
    pub superclass: Option<u16>,
    pub interfaces: Vec<u16>,
    pub source_file: Option<String>,
    pub class_data: Option<ClassData>,
    pub annotations: Vec<Annotation>,
    pub static_values: Vec<EncodedValue>,
}
#[derive(Debug, Clone)]
pub struct ClassData {
    pub static_fields: Vec<DexField>,
    pub instance_fields: Vec<DexField>,
    pub direct_methods: Vec<DexMethod>,
    pub virtual_methods: Vec<DexMethod>,
}
#[derive(Debug, Clone)]
pub struct DexField {
    pub access: u32,
    pub field_idx: u32,
    pub initial_value: Option<EncodedValue>,
    pub annotations: Vec<Annotation>,
}
#[derive(Debug, Clone)]
pub struct DexMethod {
    pub access: u32,
    pub method_idx: u32,
    pub code: Option<Code>,
    pub annotations: Vec<Annotation>,
    pub param_annotations: Vec<Vec<Annotation>>,
}
#[derive(Debug, Clone)]
pub struct Code {
    pub registers: u16,
    pub ins: u16,
    pub outs: u16,
    pub tries: Vec<TryBlock>,
    pub debug: Option<DebugInfo>,
    pub insns: Vec<u16>,
    pub insns_decoded: Vec<Insn>,
    #[doc(hidden)]
    pub debug_raw_off: u32,
}
#[derive(Debug, Clone)]
pub struct TryBlock {
    pub start_addr: u32,
    pub insn_count: u16,
    pub handlers: Vec<ExceptionHandler>,
}
#[derive(Debug, Clone)]
pub struct ExceptionHandler {
    pub exception_type: Option<u16>,
    pub handler_addr: u32,
}
#[derive(Debug, Clone)]
pub struct DebugInfo {
    pub line_start: i32,
    pub param_names: Vec<Option<String>>,
    pub items: Vec<DebugItem>,
}
#[derive(Debug, Clone)]
pub enum DebugItem {
    LineNumber {
        code_address: u32,
        line: i32,
    },
    StartLocal {
        code_address: u32,
        register: u32,
        name: Option<String>,
        type_: Option<u16>,
        signature: Option<String>,
    },
    EndLocal {
        code_address: u32,
        register: u32,
        name: Option<String>,
        type_: Option<u16>,
        signature: Option<String>,
    },
    RestartLocal {
        code_address: u32,
        register: u32,
        name: Option<String>,
        type_: Option<u16>,
        signature: Option<String>,
    },
    PrologueEnd {
        code_address: u32,
    },
    EpilogueBegin {
        code_address: u32,
    },
    SetSourceFile {
        code_address: u32,
        source_file: Option<String>,
    },
}
#[derive(Debug, Clone)]
pub struct Annotation {
    pub visibility: u8,
    pub type_: u16,
    pub elements: Vec<AnnotationElement>,
}
#[derive(Debug, Clone)]
pub struct AnnotationElement {
    pub name: u32,
    pub value: EncodedValue,
}
#[derive(Debug, Clone)]
pub enum EncodedValue {
    Boolean(bool),
    Byte(i8),
    Char(u16),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Annotation(Annotation),
    Array(Vec<EncodedValue>),
    String(u32),
    Field(u16),
    Enum(u16),
    Method(u16),
    Type(u16),
    MethodProto(u16),
    MethodHandle(u16),
    Null,
}
#[derive(Debug, Clone)]
pub struct Insn {
    pub opcode: u16,
    pub code_units: u32,
    pub data: InsnData,
    pub original_opcode: Option<u16>,
}
#[derive(Debug, Clone)]
pub enum InsnData {
    Goto8 {
        offset: i32,
    },
    Goto16 {
        offset: i32,
    },
    Goto32 {
        offset: i32,
    },
    Simple,
    RegLit4 {
        reg: u8,
        literal: i32,
    },
    Reg11 {
        reg: u16,
    },
    Reg2Nib {
        a: u8,
        b: u8,
    },
    RegLit16 {
        a: u16,
        b: i16,
    },
    Reg2Nib2 {
        a: u8,
        b: u8,
        literal: i16,
    },
    RegLit {
        reg: u16,
        literal: i32,
    },
    RegLitHigh {
        reg: u8,
        literal: i32,
    },
    RegLit64 {
        reg: u8,
        literal: i64,
    },
    RegBranch {
        a: u8,
        b: u8,
        offset: i16,
    },
    RegBranch21 {
        reg: u8,
        offset: i16,
    },
    RegBranch31 {
        reg: u8,
        offset: i32,
    },
    Reg2Full {
        a: u16,
        b: u16,
    },
    Reg3 {
        a: u8,
        b: u8,
        c: u8,
    },
    RegIndex {
        reg: u8,
        index: u16,
    },
    RegIndex2Nib {
        a: u8,
        b: u8,
        index: u16,
    },
    RegIndex32 {
        reg: u8,
        index: u32,
    },
    Invoke35 {
        count: u8,
        regs: [u8; 5],
        index: u16,
    },
    InvokeRange {
        count: u16,
        start: u16,
        index: u16,
    },
    Invoke45 {
        count: u8,
        regs: [u8; 5],
        index: u16,
        index2: u16,
    },
    InvokeRangeD {
        count: u16,
        start: u16,
        index: u16,
        index2: u16,
    },
    PackedSwitchPayload {
        first_key: i32,
        targets: Vec<i32>,
    },
    SparseSwitchPayload {
        keys: Vec<i32>,
        targets: Vec<i32>,
    },
    ArrayPayload {
        element_width: u16,
        elements: Vec<u8>,
    },
}
pub struct Dex {
    pub strings: Vec<String>,
    pub type_ids: Vec<u32>,
    pub proto_ids: Vec<ProtoId>,
    pub field_ids: Vec<FieldId>,
    pub method_ids: Vec<MethodId>,
    pub class_defs: Vec<ClassDef>,
    pub method_handles: Vec<MethodHandle>,
    pub call_sites: Vec<CallSite>,
    pub dex_version: u32,
    pub api_level: i32,
    pub utf16_overrides: std::collections::HashMap<u32, Vec<u16>>,
}
impl Dex {
    pub fn string_or_empty(&self, idx: u32) -> &str {
        self.strings
            .get(idx as usize)
            .map(|s| s.as_str())
            .unwrap_or("")
    }
    pub fn type_str(&self, idx: u16) -> &str {
        let s = self
            .type_ids
            .get(idx as usize)
            .and_then(|&s| self.strings.get(s as usize));
        s.map(|s| s.as_str()).unwrap_or("")
    }
    pub fn field(&self, idx: u16) -> Option<&FieldId> {
        self.field_ids.get(idx as usize)
    }
    pub fn method(&self, idx: u16) -> Option<&MethodId> {
        self.method_ids.get(idx as usize)
    }
    pub fn proto(&self, idx: u16) -> Option<&ProtoId> {
        self.proto_ids.get(idx as usize)
    }
}
