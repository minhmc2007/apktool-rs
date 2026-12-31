mod common;

use apktool_rs::dex::format::decode_instructions_for_version;
use apktool_rs::dex::opcodes::opcode_for_version;

#[test]
fn decode_instructions() {
    let Some(d) = common::sample_dex() else {
        return;
    };
    let mut methods = 0usize;
    let mut total_insns = 0usize;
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
                if insn.opcode != 0 {
                    assert!(opcode_for_version(insn.opcode, d.dex_version).is_some());
                }
            }
            methods += 1;
            total_insns += insns.len();
        }
    }
    assert!(methods > 0, "expected methods with code");
    assert!(total_insns > 0, "expected decoded instructions");
}
