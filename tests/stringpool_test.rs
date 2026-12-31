use apktool_rs::res::arsc::ArscParser;

#[test]
fn parse_betteralarm_arsc() {
    let data = std::fs::read("/home/z/my-project/apks/BetterAlarm.apk").unwrap();
    let zip = apktool_rs::zip::ZipFile::from_bytes(data).unwrap();
    let arsc = zip.read("resources.arsc").unwrap();
    let mut parser = ArscParser::new(false, false);
    parser.parse(&arsc).unwrap();
    let t = &parser.table;
    let gi = t.get_package_group_index(0x7F).unwrap();
    let group = &t.package_groups[gi];
    let pkg = group.base();
    let specs: Vec<String> = pkg.type_specs.values().map(|ts| format!("{}:{}", ts.type_id, ts.name)).collect();
    println!("type specs: {:?}", specs);
    println!("entry specs: {}", pkg.entry_specs.len());
    let some_names: Vec<String> = pkg.entry_specs.values().take(10).map(|s| s.name.clone()).collect();
    println!("names: {:?}", some_names);
    assert!(specs.iter().any(|s| s.contains("string")));
    assert!(pkg.entry_specs.len() > 100);
}
