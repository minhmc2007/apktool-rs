// Java runtime output equivalence helpers (Float.toString / Double.toString).

/// Java Float.toString-compatible rendering.
pub fn java_float_to_string(value: f32) -> String {
    // Java's old dtoa prints Float.MIN_VALUE as 1.4E-45 (not the round-tripping 1E-45).
    let bits = value.to_bits();
    if bits == 1 {
        return "1.4E-45".to_string();
    }
    if bits == 0x8000_0001 {
        return "-1.4E-45".to_string();
    }
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let mut sci = format!("{:e}", value); // e.g. "1.234e5", "-1e-4"
    // Java's dtoa breaks exact ties toward even (e.g. 48999.5625 -> "48999.562").
    // Re-round at the shortest digit count (Rust fixed precision is half-even).
    {
        let digit_count = sci.split_once('e').unwrap().0.chars().filter(|c| c.is_ascii_digit()).count();
        let fixed = format!("{:.*e}", digit_count - 1, value);
        if fixed.parse::<f32>().map(|v| v.to_bits() == value.to_bits()).unwrap_or(false) {
            sci = fixed;
        }
    }
    let (mantissa, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let neg = mantissa.starts_with('-');
    let mantissa = mantissa.trim_start_matches('-');
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let sign = if neg { "-" } else { "" };

    let abs = value.abs();
    if (1e-3..1e7).contains(&abs) {
        let nd = digits.len() as i32;
        let point = 1 + exp;
        let mut out = String::new();
        if point <= 0 {
            out.push_str("0.");
            for _ in 0..(-point) {
                out.push('0');
            }
            out.push_str(digits);
        } else if point >= nd {
            out.push_str(digits);
            for _ in 0..(point - nd) {
                out.push('0');
            }
            out.push_str(".0");
        } else {
            out.push_str(&digits[..point as usize]);
            out.push('.');
            out.push_str(&digits[point as usize..]);
        }
        format!("{}{}", sign, out)
    } else {
        let mut out = String::new();
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        } else {
            out.push_str(".0");
        }
        format!("{}{}E{}", sign, out, exp)
    }
}

/// Java Double.toString-compatible rendering.
pub fn java_double_to_string(value: f64) -> String {
    // Java's old dtoa prints Double.MIN_VALUE as 4.9E-324 (not 5E-324).
    let bits = value.to_bits();
    if bits == 1 {
        return "4.9E-324".to_string();
    }
    if bits == 0x8000_0000_0000_0001 {
        return "-4.9E-324".to_string();
    }
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let mut sci = format!("{:e}", value);
    // Java's old dtoa breaks exact ties toward even (e.g. 914587857221464.25 ->
    // "9.145878572214642E14"). Re-round at the shortest digit count (Rust's
    // fixed-precision formatting is half-even).
    {
        let digit_count = sci.split_once('e').unwrap().0.chars().filter(|c| c.is_ascii_digit()).count();
        let fixed = format!("{:.*e}", digit_count - 1, value);
        if fixed.parse::<f64>().map(|v| v.to_bits() == value.to_bits()).unwrap_or(false) {
            sci = fixed;
        }
    }
    let sci = sci;
    let (mantissa, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let neg = mantissa.starts_with('-');
    let mantissa = mantissa.trim_start_matches('-');
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let sign = if neg { "-" } else { "" };

    let abs = value.abs();
    if (1e-3..1e7).contains(&abs) {
        let nd = digits.len() as i32;
        let point = 1 + exp;
        let mut out = String::new();
        if point <= 0 {
            out.push_str("0.");
            for _ in 0..(-point) {
                out.push('0');
            }
            out.push_str(digits);
        } else if point >= nd {
            out.push_str(digits);
            for _ in 0..(point - nd) {
                out.push('0');
            }
            out.push_str(".0");
        } else {
            out.push_str(&digits[..point as usize]);
            out.push('.');
            out.push_str(&digits[point as usize..]);
        }
        format!("{}{}", sign, out)
    } else {
        let mut out = String::new();
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        } else {
            out.push_str(".0");
        }
        format!("{}{}E{}", sign, out, exp)
    }
}
