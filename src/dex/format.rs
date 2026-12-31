use super::model::*;
fn s8(v: u8) -> i32 {
    v as i8 as i32
}
fn s16(v: u16) -> i16 {
    v as i16
}
fn read_i32(insns: &[u16], j: usize) -> Option<i32> {
    Some(((*insns.get(j)? as u32) | ((*insns.get(j + 1)? as u32) << 16)) as i32)
}
pub fn decode_instructions(insns: &[u16]) -> Vec<Insn> {
    decode_instructions_for_version(insns, 39)
}
pub fn decode_instructions_for_version(insns: &[u16], dex_version: u32) -> Vec<Insn> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < insns.len() {
        let unit = insns[i];
        match decode_one(insns, i, dex_version) {
            Some(insn) => {
                let cu = insn.code_units as usize;
                i += cu.max(1);
                out.push(insn);
            }
            None => {
                let original = unit & 0xff;
                out.push(Insn {
                    opcode: 0,
                    code_units: 1,
                    data: InsnData::Simple,
                    original_opcode: Some(original),
                });
                i += 1;
            }
        }
    }
    out
}
fn decode_one(insns: &[u16], i: usize, dex_version: u32) -> Option<Insn> {
    let unit = insns[i];
    let opcode_value = if (unit & 0xff) == 0 {
        unit
    } else {
        unit & 0xff
    };
    let op = super::opcodes::opcode_for_version(opcode_value, dex_version)?;
    let b1 = ((unit >> 8) & 0xff) as u8;
    let a_nib = (unit >> 12) & 0xf;
    let b_nib = (unit >> 8) & 0xf;
    let mk = |data: InsnData, code_units: u32| Insn {
        opcode: opcode_value,
        code_units,
        data,
        original_opcode: None,
    };
    use super::opcodes::*;
    Some(match op.format {
        FMT_FORMAT10X => mk(InsnData::Simple, 1),
        FMT_FORMAT12X => mk(
            InsnData::Reg2Nib {
                a: b_nib as u8,
                b: a_nib as u8,
            },
            1,
        ),
        FMT_FORMAT11X => mk(InsnData::Reg11 { reg: b1 as u16 }, 1),
        FMT_FORMAT11N => mk(
            InsnData::RegLit4 {
                reg: b_nib as u8,
                literal: if a_nib >= 8 {
                    a_nib as i32 - 16
                } else {
                    a_nib as i32
                },
            },
            1,
        ),
        FMT_FORMAT10T => mk(InsnData::Goto8 { offset: s8(b1) }, 1),
        FMT_FORMAT20T => {
            let bbbb = *insns.get(i + 1)?;
            mk(
                InsnData::Goto16 {
                    offset: s16(bbbb) as i32,
                },
                2,
            )
        }
        FMT_FORMAT20BC => {
            let bbbb = *insns.get(i + 1)?;
            mk(
                InsnData::Reg2Nib2 {
                    a: b1,
                    b: 0,
                    literal: bbbb as i16,
                },
                2,
            )
        }
        FMT_FORMAT22X | FMT_FORMAT22B => {
            let bbbb = *insns.get(i + 1)?;
            if op.format == FMT_FORMAT22X {
                mk(
                    InsnData::Reg2Full {
                        a: b1 as u16,
                        b: bbbb,
                    },
                    2,
                )
            } else {
                mk(
                    InsnData::Reg2Nib2 {
                        a: b1,
                        b: (bbbb & 0xff) as u8,
                        literal: ((bbbb >> 8) & 0xff) as u8 as i8 as i16,
                    },
                    2,
                )
            }
        }
        FMT_FORMAT32X => {
            let aaaa = *insns.get(i + 1)?;
            let bbbb = *insns.get(i + 2)?;
            mk(InsnData::Reg2Full { a: aaaa, b: bbbb }, 3)
        }
        FMT_FORMAT21S | FMT_FORMAT21IH | FMT_FORMAT21LH => {
            let bbbb = *insns.get(i + 1)?;
            match op.format {
                FMT_FORMAT21S => mk(
                    InsnData::RegLit16 {
                        a: b1 as u16,
                        b: s16(bbbb),
                    },
                    2,
                ),
                _ => mk(
                    InsnData::RegLitHigh {
                        reg: b1,
                        literal: s16(bbbb) as i32,
                    },
                    2,
                ),
            }
        }
        FMT_FORMAT21T => {
            let bbbb = *insns.get(i + 1)?;
            mk(
                InsnData::RegBranch21 {
                    reg: b1,
                    offset: s16(bbbb),
                },
                2,
            )
        }
        FMT_FORMAT21C | FMT_FORMAT31T | FMT_FORMAT31C => {
            let bbbb = *insns.get(i + 1)?;
            match op.format {
                FMT_FORMAT31C => {
                    let bbbbbbbb = ((*insns.get(i + 2)? as u32) << 16) | bbbb as u32;
                    mk(
                        InsnData::RegIndex32 {
                            reg: b1,
                            index: bbbbbbbb,
                        },
                        3,
                    )
                }
                FMT_FORMAT31T => {
                    let offset = ((*insns.get(i + 2)? as u32) << 16) | bbbb as u32;
                    mk(
                        InsnData::RegBranch31 {
                            reg: b1,
                            offset: offset as i32,
                        },
                        3,
                    )
                }
                _ => mk(
                    InsnData::RegIndex {
                        reg: b1,
                        index: bbbb,
                    },
                    2,
                ),
            }
        }
        FMT_FORMAT31I => {
            let bbbb = *insns.get(i + 1)?;
            let bbbbbbbb = ((*insns.get(i + 2)? as u32) << 16) | bbbb as u32;
            mk(
                InsnData::RegLit {
                    reg: b1 as u16,
                    literal: bbbbbbbb as i32,
                },
                3,
            )
        }
        FMT_FORMAT51L => {
            let u1 = *insns.get(i + 1)? as u64;
            let u2 = *insns.get(i + 2)? as u64;
            let u3 = *insns.get(i + 3)? as u64;
            let u4 = *insns.get(i + 4)? as u64;
            let lit = (u1 | (u2 << 16) | (u3 << 32) | (u4 << 48)) as i64;
            mk(
                InsnData::RegLit64 {
                    reg: b1,
                    literal: lit,
                },
                5,
            )
        }
        FMT_FORMAT23X => {
            let u2 = *insns.get(i + 1)?;
            mk(
                InsnData::Reg3 {
                    a: b1,
                    b: (u2 & 0xff) as u8,
                    c: ((u2 >> 8) & 0xff) as u8,
                },
                2,
            )
        }
        FMT_FORMAT22T => {
            let bbbb = *insns.get(i + 1)?;
            mk(
                InsnData::RegBranch {
                    a: b_nib as u8,
                    b: a_nib as u8,
                    offset: s16(bbbb),
                },
                2,
            )
        }
        FMT_FORMAT22S => {
            let bbbb = *insns.get(i + 1)?;
            mk(
                InsnData::Reg2Nib2 {
                    a: b_nib as u8,
                    b: a_nib as u8,
                    literal: s16(bbbb),
                },
                2,
            )
        }
        FMT_FORMAT22C | FMT_FORMAT22CS => {
            let bbbb = *insns.get(i + 1)?;
            mk(
                InsnData::RegIndex2Nib {
                    a: b_nib as u8,
                    b: a_nib as u8,
                    index: bbbb,
                },
                2,
            )
        }
        FMT_FORMAT30T => {
            let off =
                (((*insns.get(i + 2)? as u32) << 16) | (*insns.get(i + 1)? as u32) & 0xffff) as i32;
            mk(InsnData::Goto32 { offset: off }, 3)
        }
        FMT_FORMAT35C | FMT_FORMAT35MI | FMT_FORMAT35MS => {
            let index = *insns.get(i + 1)?;
            let u3 = *insns.get(i + 2)?;
            let g = b_nib as u8;
            let count = a_nib as u8;
            mk(
                InsnData::Invoke35 {
                    count,
                    regs: [
                        (u3 & 0xf) as u8,
                        ((u3 >> 4) & 0xf) as u8,
                        ((u3 >> 8) & 0xf) as u8,
                        ((u3 >> 12) & 0xf) as u8,
                        g,
                    ],
                    index,
                },
                3,
            )
        }
        FMT_FORMAT3RC | FMT_FORMAT3RMI | FMT_FORMAT3RMS => {
            let index = *insns.get(i + 1)?;
            let start = *insns.get(i + 2)?;
            mk(
                InsnData::InvokeRange {
                    count: b1 as u16,
                    start,
                    index,
                },
                3,
            )
        }
        FMT_FORMAT45CC => {
            let index = *insns.get(i + 1)?;
            let u3 = *insns.get(i + 2)?;
            let index2 = *insns.get(i + 3)?;
            let g = b_nib as u8;
            let count = a_nib as u8;
            mk(
                InsnData::Invoke45 {
                    count,
                    regs: [
                        (u3 & 0xf) as u8,
                        ((u3 >> 4) & 0xf) as u8,
                        ((u3 >> 8) & 0xf) as u8,
                        ((u3 >> 12) & 0xf) as u8,
                        g,
                    ],
                    index,
                    index2,
                },
                4,
            )
        }
        FMT_FORMAT4RCC => {
            let index = *insns.get(i + 1)?;
            let start = *insns.get(i + 2)?;
            let index2 = *insns.get(i + 3)?;
            mk(
                InsnData::InvokeRangeD {
                    count: b1 as u16,
                    start,
                    index,
                    index2,
                },
                4,
            )
        }
        FMT_PACKEDSWITCHPAYLOAD => {
            let size = *insns.get(i + 1)? as usize;
            let total_units = 4usize.checked_add(size.checked_mul(2)?)?;
            if i.checked_add(total_units)? > insns.len() {
                return None;
            }
            let first_key = read_i32(insns, i + 2)?;
            let mut targets = Vec::with_capacity(size);
            for k in 0..size {
                targets.push(read_i32(insns, i + 4 + 2 * k)?);
            }
            mk(
                InsnData::PackedSwitchPayload { first_key, targets },
                total_units as u32,
            )
        }
        FMT_SPARSESWITCHPAYLOAD => {
            let size = *insns.get(i + 1)? as usize;
            let total_units = 2usize.checked_add(size.checked_mul(4)?)?;
            if i.checked_add(total_units)? > insns.len() {
                return None;
            }
            let mut keys = Vec::with_capacity(size);
            for k in 0..size {
                keys.push(read_i32(insns, i + 2 + 2 * k)?);
            }
            let mut targets = Vec::with_capacity(size);
            for k in 0..size {
                targets.push(read_i32(insns, i + 2 + 2 * size + 2 * k)?);
            }
            mk(
                InsnData::SparseSwitchPayload { keys, targets },
                total_units as u32,
            )
        }
        FMT_ARRAYPAYLOAD => {
            let element_width = *insns.get(i + 1)?;
            let size = ((*insns.get(i + 3)? as u64) << 16) | *insns.get(i + 2)? as u64;
            let byte_count = size.checked_mul(element_width as u64)?;
            let total_units = usize::try_from((byte_count + 1) / 2).ok()?;
            if i.checked_add(4)?.checked_add(total_units)? > insns.len() {
                return None;
            }
            let byte_count = usize::try_from(byte_count).ok()?;
            let mut elements = Vec::with_capacity(byte_count);
            for j in 0..total_units {
                let u = insns[i + 4 + j];
                elements.push((u & 0xff) as u8);
                elements.push(((u >> 8) & 0xff) as u8);
            }
            elements.truncate(byte_count);
            mk(
                InsnData::ArrayPayload {
                    element_width,
                    elements,
                },
                u32::try_from(4 + total_units).ok()?,
            )
        }
        _ => return None,
    })
}
