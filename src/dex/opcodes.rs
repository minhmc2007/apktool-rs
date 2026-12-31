// Opcode table generated from dexlib2 Opcode.java (see scripts/gen_opcodes.py).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind { None, String, Type, Field, Method, MethodProto, CallSite, MethodHandle }

pub const CAN_THROW: u32 = 0x1;
pub const ODEX_ONLY: u32 = 0x2;
pub const CAN_CONTINUE: u32 = 0x4;
pub const SETS_RESULT: u32 = 0x8;
pub const SETS_REGISTER: u32 = 0x10;
pub const SETS_WIDE_REGISTER: u32 = 0x20;
pub const QUICK_FIELD_ACCESSOR: u32 = 0x40;
pub const VOLATILE_FIELD_ACCESSOR: u32 = 0x80;
pub const STATIC_FIELD_ACCESSOR: u32 = 0x100;
pub const JUMBO_OPCODE: u32 = 0x200;
pub const CAN_INITIALIZE_REFERENCE: u32 = 0x400;

#[derive(Debug, Clone, Copy)]
pub struct OpcodeInfo {
    pub value: u16,
    pub name: &'static str,
    pub reference: RefKind,
    pub reference2: RefKind,
    pub format: u8,
    pub flags: u32,
}

pub const FMT_FORMAT10X: u8 = 0;
pub const FMT_FORMAT12X: u8 = 1;
pub const FMT_FORMAT22X: u8 = 2;
pub const FMT_FORMAT32X: u8 = 3;
pub const FMT_FORMAT11X: u8 = 4;
pub const FMT_FORMAT11N: u8 = 5;
pub const FMT_FORMAT21S: u8 = 6;
pub const FMT_FORMAT31I: u8 = 7;
pub const FMT_FORMAT21IH: u8 = 8;
pub const FMT_FORMAT51L: u8 = 9;
pub const FMT_FORMAT21LH: u8 = 10;
pub const FMT_FORMAT21C: u8 = 11;
pub const FMT_FORMAT31C: u8 = 12;
pub const FMT_FORMAT22C: u8 = 13;
pub const FMT_FORMAT35C: u8 = 14;
pub const FMT_FORMAT3RC: u8 = 15;
pub const FMT_FORMAT31T: u8 = 16;
pub const FMT_FORMAT10T: u8 = 17;
pub const FMT_FORMAT20T: u8 = 18;
pub const FMT_FORMAT30T: u8 = 19;
pub const FMT_FORMAT23X: u8 = 20;
pub const FMT_FORMAT22T: u8 = 21;
pub const FMT_FORMAT21T: u8 = 22;
pub const FMT_FORMAT22S: u8 = 23;
pub const FMT_FORMAT22B: u8 = 24;
pub const FMT_FORMAT20BC: u8 = 25;
pub const FMT_FORMAT35MI: u8 = 26;
pub const FMT_FORMAT3RMI: u8 = 27;
pub const FMT_FORMAT22CS: u8 = 28;
pub const FMT_FORMAT35MS: u8 = 29;
pub const FMT_FORMAT3RMS: u8 = 30;
pub const FMT_PACKEDSWITCHPAYLOAD: u8 = 31;
pub const FMT_SPARSESWITCHPAYLOAD: u8 = 32;
pub const FMT_ARRAYPAYLOAD: u8 = 33;
pub const FMT_FORMAT45CC: u8 = 34;
pub const FMT_FORMAT4RCC: u8 = 35;

pub static OPCODES: &[OpcodeInfo] = &[
    OpcodeInfo { value: 0x00, name: "nop", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT10X, flags: 0x4 },
    OpcodeInfo { value: 0x01, name: "move", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x02, name: "move/from16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22X, flags: 0x14 },
    OpcodeInfo { value: 0x03, name: "move/16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT32X, flags: 0x14 },
    OpcodeInfo { value: 0x04, name: "move-wide", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x05, name: "move-wide/from16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22X, flags: 0x34 },
    OpcodeInfo { value: 0x06, name: "move-wide/16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT32X, flags: 0x34 },
    OpcodeInfo { value: 0x07, name: "move-object", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x08, name: "move-object/from16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22X, flags: 0x14 },
    OpcodeInfo { value: 0x09, name: "move-object/16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT32X, flags: 0x14 },
    OpcodeInfo { value: 0x0a, name: "move-result", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x14 },
    OpcodeInfo { value: 0x0b, name: "move-result-wide", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x34 },
    OpcodeInfo { value: 0x0c, name: "move-result-object", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x14 },
    OpcodeInfo { value: 0x0d, name: "move-exception", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x14 },
    OpcodeInfo { value: 0x0e, name: "return-void", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT10X, flags: 0x0 },
    OpcodeInfo { value: 0x0f, name: "return", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x0 },
    OpcodeInfo { value: 0x10, name: "return-wide", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x0 },
    OpcodeInfo { value: 0x11, name: "return-object", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x0 },
    OpcodeInfo { value: 0x12, name: "const/4", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11N, flags: 0x14 },
    OpcodeInfo { value: 0x13, name: "const/16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21S, flags: 0x14 },
    OpcodeInfo { value: 0x14, name: "const", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT31I, flags: 0x14 },
    OpcodeInfo { value: 0x15, name: "const/high16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21IH, flags: 0x14 },
    OpcodeInfo { value: 0x16, name: "const-wide/16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21S, flags: 0x34 },
    OpcodeInfo { value: 0x17, name: "const-wide/32", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT31I, flags: 0x34 },
    OpcodeInfo { value: 0x18, name: "const-wide", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT51L, flags: 0x34 },
    OpcodeInfo { value: 0x19, name: "const-wide/high16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21LH, flags: 0x34 },
    OpcodeInfo { value: 0x1a, name: "const-string", reference: RefKind::String, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x15 },
    OpcodeInfo { value: 0x1b, name: "const-string/jumbo", reference: RefKind::String, reference2: RefKind::None, format: FMT_FORMAT31C, flags: 0x15 },
    OpcodeInfo { value: 0x1c, name: "const-class", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x15 },
    OpcodeInfo { value: 0x1d, name: "monitor-enter", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x5 },
    OpcodeInfo { value: 0x1e, name: "monitor-exit", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x5 },
    OpcodeInfo { value: 0x1f, name: "check-cast", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x15 },
    OpcodeInfo { value: 0x20, name: "instance-of", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x21, name: "array-length", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x15 },
    OpcodeInfo { value: 0x22, name: "new-instance", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x15 },
    OpcodeInfo { value: 0x23, name: "new-array", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x24, name: "filled-new-array", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0xd },
    OpcodeInfo { value: 0x25, name: "filled-new-array/range", reference: RefKind::Type, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0xd },
    OpcodeInfo { value: 0x26, name: "fill-array-data", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT31T, flags: 0x4 },
    OpcodeInfo { value: 0x27, name: "throw", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT11X, flags: 0x1 },
    OpcodeInfo { value: 0x28, name: "goto", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT10T, flags: 0x0 },
    OpcodeInfo { value: 0x29, name: "goto/16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT20T, flags: 0x0 },
    OpcodeInfo { value: 0x2a, name: "goto/32", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT30T, flags: 0x0 },
    OpcodeInfo { value: 0x2b, name: "packed-switch", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT31T, flags: 0x4 },
    OpcodeInfo { value: 0x2c, name: "sparse-switch", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT31T, flags: 0x4 },
    OpcodeInfo { value: 0x2d, name: "cmpl-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x2e, name: "cmpg-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x2f, name: "cmpl-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x30, name: "cmpg-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x31, name: "cmp-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x32, name: "if-eq", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22T, flags: 0x4 },
    OpcodeInfo { value: 0x33, name: "if-ne", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22T, flags: 0x4 },
    OpcodeInfo { value: 0x34, name: "if-lt", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22T, flags: 0x4 },
    OpcodeInfo { value: 0x35, name: "if-ge", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22T, flags: 0x4 },
    OpcodeInfo { value: 0x36, name: "if-gt", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22T, flags: 0x4 },
    OpcodeInfo { value: 0x37, name: "if-le", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22T, flags: 0x4 },
    OpcodeInfo { value: 0x38, name: "if-eqz", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21T, flags: 0x4 },
    OpcodeInfo { value: 0x39, name: "if-nez", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21T, flags: 0x4 },
    OpcodeInfo { value: 0x3a, name: "if-ltz", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21T, flags: 0x4 },
    OpcodeInfo { value: 0x3b, name: "if-gez", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21T, flags: 0x4 },
    OpcodeInfo { value: 0x3c, name: "if-gtz", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21T, flags: 0x4 },
    OpcodeInfo { value: 0x3d, name: "if-lez", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT21T, flags: 0x4 },
    OpcodeInfo { value: 0x44, name: "aget", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x45, name: "aget-wide", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x35 },
    OpcodeInfo { value: 0x46, name: "aget-object", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x47, name: "aget-boolean", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x48, name: "aget-byte", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x49, name: "aget-char", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x4a, name: "aget-short", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x4b, name: "aput", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x4c, name: "aput-wide", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x4d, name: "aput-object", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x4e, name: "aput-boolean", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x4f, name: "aput-byte", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x50, name: "aput-char", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x51, name: "aput-short", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x5 },
    OpcodeInfo { value: 0x52, name: "iget", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x53, name: "iget-wide", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x35 },
    OpcodeInfo { value: 0x54, name: "iget-object", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x55, name: "iget-boolean", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x56, name: "iget-byte", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x57, name: "iget-char", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x58, name: "iget-short", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x15 },
    OpcodeInfo { value: 0x59, name: "iput", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x5a, name: "iput-wide", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x5b, name: "iput-object", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x5c, name: "iput-boolean", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x5d, name: "iput-byte", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x5e, name: "iput-char", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x5f, name: "iput-short", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x5 },
    OpcodeInfo { value: 0x60, name: "sget", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x115 },
    OpcodeInfo { value: 0x61, name: "sget-wide", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x135 },
    OpcodeInfo { value: 0x62, name: "sget-object", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x115 },
    OpcodeInfo { value: 0x63, name: "sget-boolean", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x115 },
    OpcodeInfo { value: 0x64, name: "sget-byte", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x115 },
    OpcodeInfo { value: 0x65, name: "sget-char", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x115 },
    OpcodeInfo { value: 0x66, name: "sget-short", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x115 },
    OpcodeInfo { value: 0x67, name: "sput", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x68, name: "sput-wide", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x69, name: "sput-object", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x6a, name: "sput-boolean", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x6b, name: "sput-byte", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x6c, name: "sput-char", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x6d, name: "sput-short", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x105 },
    OpcodeInfo { value: 0x6e, name: "invoke-virtual", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0xd },
    OpcodeInfo { value: 0x6f, name: "invoke-super", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0xd },
    OpcodeInfo { value: 0x70, name: "invoke-direct", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0x40d },
    OpcodeInfo { value: 0x71, name: "invoke-static", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0xd },
    OpcodeInfo { value: 0x72, name: "invoke-interface", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0xd },
    OpcodeInfo { value: 0x74, name: "invoke-virtual/range", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0xd },
    OpcodeInfo { value: 0x75, name: "invoke-super/range", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0xd },
    OpcodeInfo { value: 0x76, name: "invoke-direct/range", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0x40d },
    OpcodeInfo { value: 0x77, name: "invoke-static/range", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0xd },
    OpcodeInfo { value: 0x78, name: "invoke-interface/range", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0xd },
    OpcodeInfo { value: 0x7b, name: "neg-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x7c, name: "not-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x7d, name: "neg-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x7e, name: "not-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x7f, name: "neg-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x80, name: "neg-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x81, name: "int-to-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x82, name: "int-to-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x83, name: "int-to-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x84, name: "long-to-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x85, name: "long-to-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x86, name: "long-to-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x87, name: "float-to-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x88, name: "float-to-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x89, name: "float-to-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x8a, name: "double-to-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x8b, name: "double-to-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0x8c, name: "double-to-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x8d, name: "int-to-byte", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x8e, name: "int-to-char", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x8f, name: "int-to-short", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0x90, name: "add-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x91, name: "sub-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x92, name: "mul-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x93, name: "div-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x94, name: "rem-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x15 },
    OpcodeInfo { value: 0x95, name: "and-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x96, name: "or-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x97, name: "xor-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x98, name: "shl-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x99, name: "shr-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x9a, name: "ushr-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0x9b, name: "add-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0x9c, name: "sub-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0x9d, name: "mul-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0x9e, name: "div-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x35 },
    OpcodeInfo { value: 0x9f, name: "rem-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x35 },
    OpcodeInfo { value: 0xa0, name: "and-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xa1, name: "or-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xa2, name: "xor-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xa3, name: "shl-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xa4, name: "shr-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xa5, name: "ushr-long", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xa6, name: "add-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0xa7, name: "sub-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0xa8, name: "mul-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0xa9, name: "div-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0xaa, name: "rem-float", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x14 },
    OpcodeInfo { value: 0xab, name: "add-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xac, name: "sub-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xad, name: "mul-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xae, name: "div-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xaf, name: "rem-double", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT23X, flags: 0x34 },
    OpcodeInfo { value: 0xb0, name: "add-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb1, name: "sub-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb2, name: "mul-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb3, name: "div-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x15 },
    OpcodeInfo { value: 0xb4, name: "rem-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x15 },
    OpcodeInfo { value: 0xb5, name: "and-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb6, name: "or-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb7, name: "xor-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb8, name: "shl-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xb9, name: "shr-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xba, name: "ushr-int/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xbb, name: "add-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xbc, name: "sub-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xbd, name: "mul-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xbe, name: "div-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x35 },
    OpcodeInfo { value: 0xbf, name: "rem-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x35 },
    OpcodeInfo { value: 0xc0, name: "and-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xc1, name: "or-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xc2, name: "xor-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xc3, name: "shl-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xc4, name: "shr-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xc5, name: "ushr-long/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xc6, name: "add-float/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xc7, name: "sub-float/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xc8, name: "mul-float/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xc9, name: "div-float/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xca, name: "rem-float/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x14 },
    OpcodeInfo { value: 0xcb, name: "add-double/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xcc, name: "sub-double/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xcd, name: "mul-double/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xce, name: "div-double/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xcf, name: "rem-double/2addr", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT12X, flags: 0x34 },
    OpcodeInfo { value: 0xd0, name: "add-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x14 },
    OpcodeInfo { value: 0xd1, name: "rsub-int", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x14 },
    OpcodeInfo { value: 0xd2, name: "mul-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x14 },
    OpcodeInfo { value: 0xd3, name: "div-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x15 },
    OpcodeInfo { value: 0xd4, name: "rem-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x15 },
    OpcodeInfo { value: 0xd5, name: "and-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x14 },
    OpcodeInfo { value: 0xd6, name: "or-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x14 },
    OpcodeInfo { value: 0xd7, name: "xor-int/lit16", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22S, flags: 0x14 },
    OpcodeInfo { value: 0xd8, name: "add-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xd9, name: "rsub-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xda, name: "mul-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xdb, name: "div-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x15 },
    OpcodeInfo { value: 0xdc, name: "rem-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x15 },
    OpcodeInfo { value: 0xdd, name: "and-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xde, name: "or-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xdf, name: "xor-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xe0, name: "shl-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xe1, name: "shr-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xe2, name: "ushr-int/lit8", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22B, flags: 0x14 },
    OpcodeInfo { value: 0xe3, name: "iget-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x97 },
    OpcodeInfo { value: 0xe4, name: "iput-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x87 },
    OpcodeInfo { value: 0xe5, name: "sget-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x197 },
    OpcodeInfo { value: 0xe6, name: "sput-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x187 },
    OpcodeInfo { value: 0xe7, name: "iget-object-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x97 },
    OpcodeInfo { value: 0xe8, name: "iget-wide-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0xb7 },
    OpcodeInfo { value: 0xe9, name: "iput-wide-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x87 },
    OpcodeInfo { value: 0xea, name: "sget-wide-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x1b7 },
    OpcodeInfo { value: 0xeb, name: "sput-wide-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x187 },
    OpcodeInfo { value: 0xed, name: "throw-verification-error", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT20BC, flags: 0x3 },
    OpcodeInfo { value: 0xee, name: "execute-inline", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT35MI, flags: 0xf },
    OpcodeInfo { value: 0xef, name: "execute-inline/range", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT3RMI, flags: 0xf },
    OpcodeInfo { value: 0xf0, name: "invoke-direct-empty", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0x40f },
    OpcodeInfo { value: 0xf0, name: "invoke-object-init/range", reference: RefKind::Method, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0x40f },
    OpcodeInfo { value: 0x73, name: "return-void-no-barrier", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT10X, flags: 0x2 },
    OpcodeInfo { value: 0xeb, name: "iput-boolean-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x47 },
    OpcodeInfo { value: 0xec, name: "iput-byte-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x47 },
    OpcodeInfo { value: 0xed, name: "iput-char-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x47 },
    OpcodeInfo { value: 0xee, name: "iput-short-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x47 },
    OpcodeInfo { value: 0xef, name: "iget-boolean-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x57 },
    OpcodeInfo { value: 0xf0, name: "iget-byte-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x57 },
    OpcodeInfo { value: 0xf1, name: "iget-char-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x57 },
    OpcodeInfo { value: 0xf2, name: "iget-short-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT22CS, flags: 0x57 },
    OpcodeInfo { value: 0xfa, name: "invoke-super-quick", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT35MS, flags: 0xf },
    OpcodeInfo { value: 0xfb, name: "invoke-super-quick/range", reference: RefKind::None, reference2: RefKind::None, format: FMT_FORMAT3RMS, flags: 0xf },
    OpcodeInfo { value: 0xfc, name: "iput-object-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT22C, flags: 0x87 },
    OpcodeInfo { value: 0xfd, name: "sget-object-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x197 },
    OpcodeInfo { value: 0xfe, name: "sput-object-volatile", reference: RefKind::Field, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x187 },
    OpcodeInfo { value: 0x100, name: "packed-switch-payload", reference: RefKind::None, reference2: RefKind::None, format: FMT_PACKEDSWITCHPAYLOAD, flags: 0x0 },
    OpcodeInfo { value: 0x200, name: "sparse-switch-payload", reference: RefKind::None, reference2: RefKind::None, format: FMT_SPARSESWITCHPAYLOAD, flags: 0x0 },
    OpcodeInfo { value: 0x300, name: "array-payload", reference: RefKind::None, reference2: RefKind::None, format: FMT_ARRAYPAYLOAD, flags: 0x0 },
    OpcodeInfo { value: 0xfa, name: "invoke-polymorphic", reference: RefKind::Method, reference2: RefKind::MethodProto, format: FMT_FORMAT45CC, flags: 0xd },
    OpcodeInfo { value: 0xfb, name: "invoke-polymorphic/range", reference: RefKind::Method, reference2: RefKind::MethodProto, format: FMT_FORMAT4RCC, flags: 0xd },
    OpcodeInfo { value: 0xfc, name: "invoke-custom", reference: RefKind::CallSite, reference2: RefKind::None, format: FMT_FORMAT35C, flags: 0xd },
    OpcodeInfo { value: 0xfd, name: "invoke-custom/range", reference: RefKind::CallSite, reference2: RefKind::None, format: FMT_FORMAT3RC, flags: 0xd },
    OpcodeInfo { value: 0xfe, name: "const-method-handle", reference: RefKind::MethodHandle, reference2: RefKind::None, format: FMT_FORMAT21C, flags: 0x15 },
];

pub fn opcode_for(value: u16) -> Option<&'static OpcodeInfo> {
    OPCODES.iter().find(|o| o.value == value)
}

pub fn odex_only(info: &OpcodeInfo) -> bool {
    (info.flags & ODEX_ONLY) != 0
}
