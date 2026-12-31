#[test]
fn tie() {
    let v = f64::from_bits(0x4309fe80a2c3bac2);
    println!("rs shortest: {:e}", v);
    let d = format!("{:e}", v).split_once('e').unwrap().0.chars().filter(|c| c.is_ascii_digit()).count();
    println!("digit count: {}", d);
    let fixed = format!("{:.*e}", d - 1, v);
    println!("fixed: {}", fixed);
    println!("fixed roundtrip: {}", fixed.parse::<f64>().map(|x| x.to_bits() == v.to_bits()).unwrap_or(false));
    println!("java_double_to_string: {}", apktool_rs::dex::res::java_double_to_string(v));
}
