#[test]
fn formats_doubles_like_java() {
    let cases = [
        (0x3fa11c5fc0000000, "0.03341960161924362"),
        (0x3fb354f0e0000000, "0.07551484555006027"),
        (0x4309fe80a2c3bac2, "9.145878572214642E14"),
    ];
    for (bits, expected) in cases {
        let value = f64::from_bits(bits);
        let formatted = apktool_rs::dex::res::java_double_to_string(value);
        assert_eq!(formatted, expected, "bits {bits:#x}");
        assert_eq!(formatted.parse::<f64>().unwrap().to_bits(), bits);
    }
}
