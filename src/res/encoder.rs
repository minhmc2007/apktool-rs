// ResStringEncoder ported from brut.androlib.res.xml.ResStringEncoder.
// All index arithmetic operates on UTF-16 code units, exactly like Java.
use crate::res::stringpool::{Span, Text};

pub const ATTR_TYPE_COLOR: u32 = 1 << 4;
pub const ATTR_TYPE_INTEGER: u32 = 1 << 2;
pub const ATTR_TYPE_FLOAT: u32 = 1 << 5;
pub const ATTR_TYPE_DIMENSION: u32 = 1 << 6;
pub const ATTR_TYPE_FRACTION: u32 = 1 << 7;
pub const ATTR_TYPE_ANY: u32 = 0x0000FFFF;

pub fn encode_text_value(text: &Text) -> String {
    match text {
        Text::Raw(s) => encode_raw_string(s, 0),
        Text::Styled(..) => encode_styled_string(text),
    }
}

pub fn encode_attribute_value(text: &Text) -> String {
    encode_attribute_value_typed(text, ATTR_TYPE_ANY)
}

pub fn encode_attribute_value_typed(text: &Text, attr_type: u32) -> String {
    match text {
        Text::Styled(..) => encode_styled_string(text),
        Text::Raw(s) => encode_raw_string(s, attr_type),
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn units_to_string(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

fn encode_styled_string(text: &Text) -> String {
    let (str_, spans) = match text {
        Text::Styled(s, spans) => (s, spans),
        _ => unreachable!(),
    };
    let su = units(str_);
    let len = su.len();
    if len == 0 && spans.is_empty() {
        return String::new();
    }

    let mut out: Vec<u16> = Vec::new();
    let mut stack: Vec<&Span> = Vec::new();
    let mut offset = 0usize;

    let mut i = 0;
    while i <= spans.len() {
        let prev_offset = offset;
        let span = if i < spans.len() {
            offset = spans[i].first_char as usize;
            Some(&spans[i])
        } else {
            offset = len;
            None
        };

        // Close nested spans that end before the current offset.
        let mut prev_offset = prev_offset;
        while let Some(prev_span) = stack.last().copied() {
            if (prev_span.last_char as usize) < offset {
                stack.pop();
                let prev_span_end = prev_span.last_char as usize + 1;
                if prev_offset < prev_span_end {
                    append_escaped_string(&mut out, &su, prev_offset, prev_span_end, 0, true);
                    prev_offset = prev_span_end;
                }
                let prev_tag = &prev_span.tag;
                let prev_tag_end = prev_tag.find(';').unwrap_or(prev_tag.len());
                out.extend_from_slice(&units(&format!("</{}>", &prev_tag[..prev_tag_end])));
            } else {
                break;
            }
        }

        // Ignore spans that start beyond nested spans.
        if prev_offset > offset {
            i += 1;
            continue;
        }

        // Flush any text between tags.
        if prev_offset < offset {
            append_escaped_string(&mut out, &su, prev_offset, offset, 0, true);
        }

        // Break if all spans have been handled.
        let span = match span {
            Some(s) => s,
            None => break,
        };

        // Start current span.
        let span_end = span.last_char as usize + 1;
        let tag = &span.tag;
        let tag_end = tag.find(';').unwrap_or(tag.len());
        if tag_end == 0 {
            i += 1;
            continue;
        }

        out.push('<' as u16);
        out.extend_from_slice(&units(&tag[..tag_end]));

        // Append the attributes.
        if tag_end < tag.len() {
            for attr in split_tag_attrs(&tag[tag_end + 1..]) {
                if attr.is_empty() {
                    continue;
                }
                let name_end = match attr.find('=') {
                    Some(n) => n,
                    None => continue,
                };
                let value_start = name_end + 1;
                out.push(' ' as u16);
                out.extend_from_slice(&units(&attr[..value_start]));
                out.push('"' as u16);
                if value_start < attr.len() {
                    append_tag_attribute_value(&mut out, &units(&attr[value_start..]));
                }
                out.push('"' as u16);
            }
        }

        // Write as a self-closing tag if needed.
        if offset == span_end {
            out.extend_from_slice(&units("/>"));
            i += 1;
            continue;
        }

        out.push('>' as u16);
        stack.push(span);
        i += 1;
    }

    units_to_string(&out)
}

/// Java pattern: ";(?=[\\p{L}_][\\p{L}\\p{N}_.-]*=)"
fn split_tag_attrs(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let chars: Vec<char> = s.chars().collect();
    let mut ci = 0;
    while ci < chars.len() {
        if chars[ci] == ';' {
            let mut j = ci + 1;
            if j < chars.len() && (chars[j].is_alphabetic() || chars[j] == '_') {
                j += 1;
                while j < chars.len()
                    && (chars[j].is_alphanumeric() || chars[j] == '_' || chars[j] == '.' || chars[j] == '-')
                {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '=' {
                    parts.push(s[start..ci].to_string());
                    start = ci + 1;
                }
            }
        }
        ci += 1;
    }
    parts.push(s[start..].to_string());
    parts
}

fn encode_raw_string(s: &str, attr_type: u32) -> String {
    let su = units(s);
    let len = su.len();
    if len == 0 {
        return String::new();
    }
    let mut out: Vec<u16> = Vec::new();
    append_escaped_string(&mut out, &su, 0, len, attr_type, false);
    let out_str = units_to_string(&out);
    if !out_str.starts_with('"') && is_ambiguous_string(&out_str, attr_type) {
        let mut res: Vec<u16> = vec!['\\' as u16];
        res.extend_from_slice(&out);
        return units_to_string(&res);
    }
    out_str
}

fn append_escaped_string(out: &mut Vec<u16>, su: &[u16], start: usize, end: usize, attr_type: u32, styled: bool) {
    let len = su.len();
    let offset = out.len();
    let mut quote = false;
    let mut prev: u16 = 0;
    let mut prev2: u16 = 0;
    let mut i = start;
    while i < end {
        let ch = su[i];
        let ch32 = ch as u32;
        if ch32 == '\n' as u32 {
            if attr_type != 0 {
                out.extend_from_slice(&units("\\n"));
            } else {
                out.push(ch);
                quote = true;
            }
        } else if ch32 == '\t' as u32 {
            out.extend_from_slice(&units("\\t"));
        } else if is_printable_u32(ch32) {
            if ch32 == '\\' as u32 {
                out.push(ch);
                out.push(ch);
            } else if attr_type == 0 {
                if ch32 == ' ' as u32 {
                    if prev == ' ' as u16 || (!styled && (i == 0 || i == len - 1)) {
                        quote = true;
                    }
                    out.push(ch);
                } else if ch32 == '\'' as u32 {
                    quote = true;
                    out.push(ch);
                } else if ch32 == '"' as u32 {
                    out.push('\\' as u16);
                    out.push(ch);
                } else if ch32 == '&' as u32 {
                    out.extend_from_slice(&units("&amp;"));
                } else if ch32 == '<' as u32 {
                    out.extend_from_slice(&units("&lt;"));
                } else if ch32 == '>' as u32 && prev == ']' as u16 && prev2 == ']' as u16 {
                    out.extend_from_slice(&units("&gt;"));
                } else {
                    out.push(ch);
                }
            } else {
                out.push(ch);
            }
        } else {
            // Java: high surrogate followed by a valid low surrogate is written raw.
            let is_high = (0xD800..0xDC00).contains(&ch32);
            if is_high && i + 1 < end {
                let low = su[i + 1] as u32;
                if (0xDC00..0xE000).contains(&low) {
                    out.push(ch);
                    out.push(su[i + 1]);
                    i += 1;
                    prev2 = prev;
                    prev = ch;
                    i += 1;
                    continue;
                }
            }
            // Non-printable: Java-style unicode escape (skip trailing NUL).
            if ch32 == 0 && i == len - 1 {
                break;
            }
            out.extend_from_slice(&units(&format!("\\u{:04x}", ch32)));
        }
        prev2 = prev;
        prev = ch;
        i += 1;
    }
    if quote {
        out.insert(offset, '"' as u16);
        out.push('"' as u16);
    }
}

fn is_printable_u32(c: u32) -> bool {
    (0x20..=0x7E).contains(&c) || (0xA0..=0xD7FF).contains(&c) || (0xE000..=0xFDCF).contains(&c)
        || (0xFDF0..=0xFFFD).contains(&c)
}

fn is_ambiguous_string(text: &str, attr_type: u32) -> bool {
    let u = units(text);
    let len = u.len();
    if len == 0 {
        return false;
    }
    let ch32 = u[0] as u32;

    // Check for a reference.
    if ch32 == '@' as u32 {
        if len == 5
            && u[1] == 'n' as u16
            && u[2] == 'u' as u16
            && u[3] == 'l' as u16
            && u[4] == 'l' as u16
        {
            return true;
        }
        if len == 6
            && u[1] == 'e' as u16
            && u[2] == 'm' as u16
            && u[3] == 'p' as u16
            && u[4] == 't' as u16
            && u[5] == 'y' as u16
        {
            return true;
        }
        for &c in u.iter().skip(1) {
            if c == '/' as u16 {
                return true;
            }
        }
        return false;
    }
    if ch32 == '?' as u32 {
        return len > 1;
    }

    if attr_type == 0 {
        return false;
    }

    // Check for a color.
    if ch32 == '#' as u32 {
        if (attr_type & ATTR_TYPE_COLOR) != 0 {
            if parse_color(text).is_some() {
                return true;
            }
        }
        return false;
    }

    // Check for an integer.
    if (attr_type & ATTR_TYPE_INTEGER) != 0 {
        if parse_int(text).is_some() {
            return true;
        }
    }

    // Check for a float or a complex value.
    let check_float = (attr_type & ATTR_TYPE_FLOAT) != 0;
    let check_dimen = (attr_type & ATTR_TYPE_DIMENSION) != 0;
    let check_fraction = (attr_type & ATTR_TYPE_FRACTION) != 0;
    if check_float || check_dimen || check_fraction {
        let mut suffix_len = 0;
        if check_dimen {
            for suffix in ["px", "dp", "dip", "sp", "pt", "in", "mm"] {
                if text.ends_with(suffix) {
                    suffix_len = suffix.len();
                    break;
                }
            }
        }
        if check_fraction && suffix_len == 0 {
            for suffix in ["%", "%p"] {
                if text.ends_with(suffix) {
                    suffix_len = suffix.len();
                    break;
                }
            }
        }
        if (check_float && suffix_len == 0) || suffix_len > 0 {
            if parse_float(&text[..len - suffix_len]).is_some() {
                return true;
            }
        }
    }
    false
}

fn append_tag_attribute_value(out: &mut Vec<u16>, s: &[u16]) {
    let mut prev: u16 = 0;
    let mut prev2: u16 = 0;
    for &ch in s.iter() {
        let c = ch as u32;
        if c == '\n' as u32 {
            out.extend_from_slice(&units("&#xA;"));
        } else if c == '\r' as u32 {
            out.extend_from_slice(&units("&#xD;"));
        } else if c == '\t' as u32 {
            out.extend_from_slice(&units("&#x9;"));
        } else if c == '"' as u32 {
            out.extend_from_slice(&units("&quot;"));
        } else if c == '&' as u32 {
            out.extend_from_slice(&units("&amp;"));
        } else if c == '<' as u32 {
            out.extend_from_slice(&units("&lt;"));
        } else if c == '>' as u32 && prev == ']' as u16 && prev2 == ']' as u16 {
            out.extend_from_slice(&units("&gt;"));
        } else {
            out.push(ch);
        }
        prev2 = prev;
        prev = ch;
    }
}

pub fn normalize_format_specifiers(s: &str) -> String {
    if s.is_empty() {
        return s.to_string();
    }
    let (sequential, positional) = find_format_specifiers(s);
    if sequential.is_empty() || sequential.len() + positional.len() < 2 {
        return s.to_string();
    }
    let u = units(s);
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0usize;
    let mut count = 0;
    for j in sequential {
        let j = j + 1;
        count += 1;
        out.extend_from_slice(&u[i..j]);
        out.extend_from_slice(&units(&count.to_string()));
        out.push('$' as u16);
        i = j;
    }
    out.extend_from_slice(&u[i..]);
    units_to_string(&out)
}

/// Returns (sequential offsets, positional offsets) in UTF-16 unit indices.
pub fn find_format_specifiers(s: &str) -> (Vec<usize>, Vec<usize>) {
    let mut sequential = Vec::new();
    let mut positional = Vec::new();
    let u = units(s);
    let len = u.len();
    let mut j = 0usize;
    while j < len {
        let mut i = j;
        while i < len && u[i] != '%' as u16 {
            i += 1;
        }
        if i == len {
            break;
        }
        j = i + 1;
        if j == len {
            sequential.push(i.saturating_sub(1));
            break;
        }
        let mut ch = u[j];
        j += 1;
        if ch == '%' as u16 {
            continue;
        }
        if (ch as u32 as u8).is_ascii_digit() && j < len {
            ch = u[j];
            j += 1;
            while (ch as u32 as u8).is_ascii_digit() && j < len {
                ch = u[j];
                j += 1;
            }
            if ch == '$' as u16 {
                positional.push(i);
                continue;
            }
        }
        sequential.push(i);
    }
    (sequential, positional)
}

// ---------------------------------------------------------------------------
// Java-compatible parsing used only for the ambiguity check.
// ---------------------------------------------------------------------------

pub fn parse_color(text: &str) -> Option<u32> {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 || chars[0] != '#' || len == 1 {
        return None;
    }
    let mut value: u32 = 0;
    match len {
        4 => {
            for &c in chars.iter().skip(1) {
                let hex = parse_hex(c)?;
                value = (value << 8) | (hex | (hex << 4));
            }
            Some(value | 0xFF000000)
        }
        5 => {
            for &c in chars.iter().skip(1) {
                let hex = parse_hex(c)?;
                value = (value << 8) | (hex | (hex << 4));
            }
            Some(value)
        }
        7 => {
            for &c in chars.iter().skip(1) {
                let hex = parse_hex(c)?;
                value = (value << 4) | hex;
            }
            Some(value | 0xFF000000)
        }
        9 => {
            for &c in chars.iter().skip(1) {
                let hex = parse_hex(c)?;
                value = (value << 4) | hex;
            }
            Some(value)
        }
        _ => None,
    }
}

fn parse_hex(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        'A'..='F' => Some(c as u32 - 'A' as u32 + 10),
        'a'..='f' => Some(c as u32 - 'a' as u32 + 10),
        _ => None,
    }
}

/// Java TextUtils.parseInt: dec or 0x hex, rejecting signs on hex.
pub fn parse_int(text: &str) -> Option<i32> {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 {
        return None;
    }
    let mut i = 0;
    let negative = chars[0] == '-';
    if (negative || chars[0] == '+') && {
        i += 1;
        i == len
    } {
        return None;
    }
    if i + 1 < len && chars[i] == '0' && (chars[i + 1] == 'x' || chars[i + 1] == 'X') {
        if negative {
            return None;
        }
        i += 2;
        if i == len {
            return None;
        }
        let mut value: i64 = 0;
        for &c in chars.iter().skip(i) {
            let hex = parse_hex(c)? as i64;
            value = (value << 4) + hex;
            if value > 0xFFFFFFFF {
                return None;
            }
        }
        return Some(value as u32 as i32);
    }
    let mut value: i64 = 0;
    for &c in chars.iter().skip(i) {
        if !c.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (c as i64 - '0' as i64);
        if negative {
            if -value < i32::MIN as i64 {
                return None;
            }
        } else if value > i32::MAX as i64 {
            return None;
        }
    }
    Some(if negative { (-value) as i32 } else { value as i32 })
}

/// Java TextUtils.parseFloat (decimal and hex float); only the accept/reject
/// behavior matters for the ambiguity check.
pub fn parse_float(text: &str) -> Option<f32> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    match t.parse::<f32>() {
        Ok(v) => {
            if v.is_finite() {
                Some(v)
            } else {
                None
            }
        }
        Err(_) => None,
    }
}
