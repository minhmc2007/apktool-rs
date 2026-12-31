mod common;

use apktool_rs::dex::format::decode_instructions_for_version;
use apktool_rs::dex::model::InsnData;
use apktool_rs::dex::opcodes::opcode_for_version;

#[test]
fn decode_switches() {
    let Some(d) = common::sample_dex() else {
        return;
    };
    let mut payloads = 0usize;
    let mut switches = 0usize;
    for cd in &d.class_defs {
        let Some(cdata) = &cd.class_data else {
            continue;
        };
        for m in cdata
            .direct_methods
            .iter()
            .chain(cdata.virtual_methods.iter())
        {
            let Some(code) = &m.code else {
                continue;
            };
            let insns = decode_instructions_for_version(&code.insns, d.dex_version);
            assert_eq!(
                insns.iter().map(|i| i.code_units as usize).sum::<usize>(),
                code.insns.len()
            );
            for insn in &insns {
                if matches!(insn.opcode, 0x0100 | 0x0200) {
                    payloads += 1;
                }
                if matches!(insn.data, InsnData::RegBranch31 { .. })
                    && matches!(
                        opcode_for_version(insn.opcode, d.dex_version).map(|op| op.name),
                        Some("packed-switch" | "sparse-switch")
                    )
                {
                    switches += 1;
                }
            }
        }
    }
    assert!(payloads > 0, "expected switch payloads");
    assert!(switches > 0, "expected switch instructions");
}
