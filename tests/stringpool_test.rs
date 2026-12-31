mod common;

use apktool_rs::res::arsc::ArscParser;

#[test]
fn parse_sample_arsc() {
    let Some(zip) = common::sample_zip() else {
        return;
    };
    let Ok(arsc) = zip.read("resources.arsc") else {
        return;
    };
    let mut parser = ArscParser::new(false, false);
    parser.parse(&arsc).unwrap();
    let t = &parser.table;
    let gi = t.get_package_group_index(0x7F).expect("app package");
    let group = &t.package_groups[gi];
    let pkg = group.base();
    assert!(pkg.type_specs.values().any(|ts| ts.name == "string"));
    assert!(!pkg.entry_specs.is_empty());
}
