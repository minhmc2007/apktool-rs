use apktool_rs::zip::ZipFile;

#[test]
fn parse_tries() {
    let data = std::fs::read("/home/z/my-project/apks/BetterAlarm.apk").unwrap();
    let zip = ZipFile::from_bytes(data).unwrap();
    let dex = zip.read("classes.dex").unwrap();
    let d = apktool_rs::dex::model::Dex::parse(&dex).unwrap();
    let mut classes_with_tries = 0;
    let mut total_tries = 0;
    for cd in &d.class_defs {
        if let Some(cdata) = &cd.class_data {
            for m in cdata.direct_methods.iter().chain(cdata.virtual_methods.iter()) {
                if let Some(code) = &m.code {
                    if !code.tries.is_empty() {
                        classes_with_tries += 1;
                        total_tries += code.tries.len();
                    }
                }
            }
        }
    }
    println!("classes with tries: {}, total try blocks: {}", classes_with_tries, total_tries);
    assert!(total_tries > 100, "tries not parsed");
}
