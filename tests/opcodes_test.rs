use apktool_rs::dex::opcodes::{opcode_for, opcode_for_version};

#[test]
fn modern_opcodes() {
    assert_eq!(opcode_for(0xfa).unwrap().name, "invoke-polymorphic");
    assert_eq!(opcode_for(0xfb).unwrap().name, "invoke-polymorphic/range");
    assert_eq!(opcode_for(0xfc).unwrap().name, "invoke-custom");
    assert_eq!(opcode_for(0xfd).unwrap().name, "invoke-custom/range");
    assert_eq!(opcode_for(0xfe).unwrap().name, "const-method-handle");
    assert_eq!(opcode_for(0xff).unwrap().name, "const-method-type");
    assert_eq!(
        opcode_for_version(0xfa, 38).unwrap().name,
        "invoke-polymorphic"
    );
    assert_eq!(
        opcode_for_version(0xff, 39).unwrap().name,
        "const-method-type"
    );
    assert_eq!(opcode_for_version(0xe3, 39).unwrap().name, "iget-quick");
    assert_eq!(
        opcode_for_version(0xeb, 39).unwrap().name,
        "iput-boolean-quick"
    );
    assert_eq!(
        opcode_for_version(0xf0, 39).unwrap().name,
        "iget-byte-quick"
    );
}

#[test]
fn legacy_opcodes() {
    for version in [0, 35, 37] {
        assert_eq!(
            opcode_for_version(0xfa, version).unwrap().name,
            "invoke-super-quick"
        );
        assert_eq!(
            opcode_for_version(0xfb, version).unwrap().name,
            "invoke-super-quick/range"
        );
        assert_eq!(
            opcode_for_version(0xfc, version).unwrap().name,
            "iput-object-volatile"
        );
        assert_eq!(
            opcode_for_version(0xfd, version).unwrap().name,
            "sget-object-volatile"
        );
        assert_eq!(
            opcode_for_version(0xfe, version).unwrap().name,
            "sput-object-volatile"
        );
        assert!(opcode_for_version(0xff, version).is_none());
    }
    assert_eq!(
        opcode_for_version(0xed, 35).unwrap().name,
        "iput-char-quick"
    );
    assert_eq!(
        opcode_for_version(0xee, 35).unwrap().name,
        "iput-short-quick"
    );
    assert_eq!(
        opcode_for_version(0xef, 35).unwrap().name,
        "iget-boolean-quick"
    );
}
