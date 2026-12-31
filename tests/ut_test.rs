use apktool_rs::dex::format::decode_instructions;
use apktool_rs::dex::model::Dex;
use apktool_rs::zip::ZipFile;

#[test]
fn debug_unicode_tables() {
    let data = std::fs::read("/home/z/my-project/apks/ConnectBot.apk").unwrap();
    let zip = ZipFile::from_bytes(data).unwrap();
    let dex_data = zip.read("classes.dex").unwrap();
    let d = Dex::parse(&dex_data).unwrap();
    for cd in &d.class_defs {
        if d.type_str(cd.class) != "Lcom/google/re2j/UnicodeTables;" { continue; }
        let cdata = cd.class_data.as_ref().unwrap();
        for m in cdata.direct_methods.iter().chain(cdata.virtual_methods.iter()) {
            let code = m.code.as_ref().unwrap();
            if code.insns.len() < 500 { continue; }
            let insns = decode_instructions(&code.insns);
            let mut addr = 0u32;
            for insn in &insns {
                let name = apktool_rs::dex::opcodes::opcode_for(insn.opcode).map(|o| o.name).unwrap_or("?");
                if addr >= 2680 && addr <= 2760 {
                    println!("addr {} {} units {}", addr, name, insn.code_units);
                }
                addr += insn.code_units;
            }
        }
    }
}
