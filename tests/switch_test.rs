use apktool_rs::dex::format::decode_instructions;
use apktool_rs::dex::model::Dex;
use apktool_rs::zip::ZipFile;

#[test]
fn debug_sparse_switch() {
    let data = std::fs::read("/home/z/my-project/apks/BetterAlarm.apk").unwrap();
    let zip = ZipFile::from_bytes(data).unwrap();
    let dex_data = zip.read("classes.dex").unwrap();
    let d = Dex::parse(&dex_data).unwrap();
    for cd in &d.class_defs {
        let ty = d.type_str(cd.class);
        if ty != "Landroidx/appcompat/app/AppCompatViewInflater;" { continue; }
        let cdata = cd.class_data.as_ref().unwrap();
        for m in cdata.direct_methods.iter().chain(cdata.virtual_methods.iter()) {
            let code = m.code.as_ref().unwrap();
            let insns = decode_instructions(&code.insns);
            let mut addr = 0u32;
            for insn in &insns {
                if insn.opcode == 0x0200 || insn.opcode == 0x0100 {
                    println!("payload {} at addr {} (size {})", insn.opcode, addr, insn.code_units);
                }
                if matches!(insn.data, apktool_rs::dex::model::InsnData::RegBranch31 { .. })
                    && apktool_rs::dex::opcodes::opcode_for(insn.opcode).map(|o| o.name).unwrap_or("?").contains("switch")
                    && !apktool_rs::dex::opcodes::opcode_for(insn.opcode).map(|o| o.name).unwrap_or("?").contains("payload") {
                    if let apktool_rs::dex::model::InsnData::RegBranch31 { reg: _, offset } = insn.data {
                        println!("switch {} at addr {} -> target {}", apktool_rs::dex::opcodes::opcode_for(insn.opcode).map(|o| o.name).unwrap_or("?"), addr, addr as i64 + offset as i64);
                    }
                }
                addr += insn.code_units;
            }
        }
    }
}
