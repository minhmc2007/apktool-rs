#[test]
fn check_this() {
    let v: i64 = 0x3fb354f0e0000000;
    let as_long = v.unsigned_abs().to_string();
    println!("as_long digits: {}", as_long);
    let as_double = format!("{:e}", f64::from_bits(v as u64));
    println!("as_double: {}", as_double);
}
