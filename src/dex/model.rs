// DEX data model, ported from dexlib2's dexbacked structures.

#[derive(Debug, Clone)]
pub struct ProtoId {
    pub shorty: u32,      // string index
    pub return_type: u16, // type index
    pub params: Vec<u16>, // type indices
}

#[derive(Debug, Clone, Copy)]
pub struct FieldId {
    pub class: u16,  // type index
    pub type_: u16,  // type index
    pub name: u32,   // string index
}

#[derive(Debug, Clone, Copy)]
pub struct MethodId {
    pub class: u16,  // type index
    pub proto: u16,  // proto index
    pub name: u32,   // string index
}

#[derive(Debug, Clone, Copy)]
pub struct MethodHandle {
    pub kind: u16, // method handle type
    pub is_field: bool,
    pub field_or_method: u16, // index into field_ids or method_ids
}

#[derive(Debug, Clone)]
pub struct CallSite {
    pub name: String,
    pub method_name: String,
    pub proto: u16,          // proto index
    pub method_handle: u16,  // method handle index
    pub extra_args: Vec<EncodedValue>,
}

#[derive(Debug, Clone)]
pub struct ClassDef {
    pub class: u16, // type index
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
    pub param_annotations: Vec<Vec<Annotation>>, // one per parameter, in order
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
    pub exception_type: Option<u16>, // None = catch-all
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
    LineNumber { code_address: u32, line: i32 },
    StartLocal { code_address: u32, register: u32, name: Option<String>, type_: Option<u16>, signature: Option<String> },
    EndLocal { code_address: u32, register: u32, name: Option<String>, type_: Option<u16>, signature: Option<String> },
    RestartLocal { code_address: u32, register: u32, name: Option<String>, type_: Option<u16>, signature: Option<String> },
    PrologueEnd { code_address: u32 },
    EpilogueBegin { code_address: u32 },
    SetSourceFile { code_address: u32, source_file: Option<String> },
}

#[derive(Debug, Clone)]
pub struct Annotation {
    pub visibility: u8,
    pub type_: u16, // type index
    pub elements: Vec<AnnotationElement>,
}

#[derive(Debug, Clone)]
pub struct AnnotationElement {
    pub name: u32, // string index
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
    String(u32),       // string index
    Field(u16),        // field index
    Enum(u16),         // field index
    Method(u16),       // method index
    Type(u16),         // type index
    MethodProto(u16),  // proto index
    MethodHandle(u16), // method handle index
    Null,
}

/// One decoded instruction.
#[derive(Debug, Clone)]
pub struct Insn {
    pub opcode: u16,     // raw opcode value (0x0100 payloads etc.)
    pub code_units: u32, // size in 16-bit code units
    pub data: InsnData,
    pub original_opcode: Option<u16>, // for unknown instructions
}

#[derive(Debug, Clone)]
pub enum InsnData {
    // Branch targets are RELATIVE offsets in code units.
    Goto8 { offset: i32 },
    Goto16 { offset: i32 },
    Goto32 { offset: i32 },
    Simple,                                  // 10x
    RegLit4 { reg: u8, literal: i32 },       // 11n
    Reg11 { reg: u16 },                      // 11x
    Reg2Nib { a: u8, b: u8 },                // 12x
    RegLit16 { a: u16, b: i16 },             // 21s
    Reg2Nib2 { a: u8, b: u8, literal: i16 }, // 22s
    RegLit { reg: u16, literal: i32 },       // 31i
    RegLitHigh { reg: u8, literal: i32 },    // 21ih / 21lh (raw literal; interpretation by opcode)
    RegLit64 { reg: u8, literal: i64 },      // 51l
    RegBranch { a: u8, b: u8, offset: i16 }, // 22t
    RegBranch21 { reg: u8, offset: i16 },    // 21t
    RegBranch31 { reg: u8, offset: i32 },    // 31t (switch/fill-array)
    Reg2Full { a: u16, b: u16 },             // 22x / 32x
    Reg3 { a: u8, b: u8, c: u8 },            // 23x
    RegIndex { reg: u8, index: u16 },        // 21c
    RegIndex2Nib { a: u8, b: u8, index: u16 },   // 22c
    RegIndex32 { reg: u8, index: u32 },      // 31c (jumbo string)
    Invoke35 { count: u8, regs: [u8; 5], index: u16 },                    // 35c
    InvokeRange { count: u16, start: u16, index: u16 },                   // 3rc
    Invoke45 { count: u8, regs: [u8; 5], index: u16, index2: u16 },       // 45cc
    InvokeRangeD { count: u16, start: u16, index: u16, index2: u16 },     // 4rcc
    PackedSwitchPayload { first_key: i32, targets: Vec<i32> },
    SparseSwitchPayload { keys: Vec<i32>, targets: Vec<i32> },
    ArrayPayload { element_width: u16, elements: Vec<u8> },
}

/// The full dex file.
pub struct Dex {
    pub strings: Vec<String>,
    pub type_ids: Vec<u32>, // string index per type id
    pub proto_ids: Vec<ProtoId>,
    pub field_ids: Vec<FieldId>,
    pub method_ids: Vec<MethodId>,
    pub class_defs: Vec<ClassDef>,
    pub method_handles: Vec<MethodHandle>,
    pub call_sites: Vec<CallSite>,
    pub api_level: i32,
    /// Strings containing lone surrogates (Java keeps them; Rust can't) stored
    /// as raw UTF-16 units, keyed by string index.
    pub utf16_overrides: std::collections::HashMap<u32, Vec<u16>>,
    pub data: Vec<u8>,
}

impl Dex {
    pub fn string(&self, idx: u32) -> Option<&str> {
        self.strings.get(idx as usize).map(|s| s.as_str())
    }
    pub fn string_or_empty(&self, idx: u32) -> &str {
        self.strings.get(idx as usize).map(|s| s.as_str()).unwrap_or("")
    }
    pub fn type_str(&self, idx: u16) -> &str {
        let s = self.type_ids.get(idx as usize).and_then(|&s| self.strings.get(s as usize));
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
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}
