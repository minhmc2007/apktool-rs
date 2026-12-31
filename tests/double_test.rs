#[test]
fn likely_double_check() {
    // The exact failing value from TwilightCalculator.
    let v: i64 = 0x3fa11c5fc0000000;
    // Test the internal sci notation functions via the public smali module.
    // We replicate the computation here using the same helpers through the lib.
    println!("value: {}", v);
    let f = f64::from_bits(v as u64);
    println!("as double: {:e} | exact: {:.20e}", f, f);
    println!("as long sci: {}", v);
}
