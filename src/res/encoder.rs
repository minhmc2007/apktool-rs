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
        Text::Styled(s, spans) => encode_styled_string(s, spans),
    }
}
pub(crate) fn encode_text_value_into(text: &Text, out: &mut String) {
    match text {
        Text::Raw(s) => encode_raw_string_into(s, 0, out),
        Text::Styled(s, spans) => out.push_str(&encode_styled_string(s, spans)),
    }
}
pub fn encode_attribute_value(text: &Text) -> String {
    encode_attribute_value_typed(text, ATTR_TYPE_ANY)
}
pub fn encode_attribute_value_typed(text: &Text, attr_type: u32) -> String {
    match text {
        Text::Styled(s, spans) => encode_styled_string(s, spans),
        Text::Raw(s) => encode_raw_string(s, attr_type),
    }
}
fn push_ascii(out: &mut Vec<u16>, value: &str) {
    out.extend(value.encode_utf16());
}
fn push_hex_escape(out: &mut String, value: u32) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('\\');
    out.push('u');
    for shift in [12, 8, 4, 0] {
        out.push(HEX[((value >> shift) & 0xF) as usize] as char);
    }
}
fn push_hex_escape_u16(out: &mut Vec<u16>, value: u32) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('\\' as u16);
    out.push('u' as u16);
    for shift in [12, 8, 4, 0] {
        out.push(HEX[((value >> shift) & 0xF) as usize] as u16);
    }
}
fn encode_styled_string(str_: &str, spans: &[Span]) -> String {
    let su: Vec<u16> = str_.encode_utf16().collect();
    let len = su.len();
    if len == 0 && spans.is_empty() {
        return String::new();
    }
    let mut out: Vec<u16> = Vec::new();
    let mut stack: Vec<&Span> = Vec::new();
    let mut offset = 0usize;
    let mut i = 0;
    while i <= spans.len() {
        let mut prev_offset = offset;
        let span = if i < spans.len() {
            offset = spans[i].first_char as usize;
            Some(&spans[i])
        } else {
            offset = len;
            None
        };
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
                push_ascii(&mut out, "</");
                push_ascii(&mut out, &prev_tag[..prev_tag_end]);
                push_ascii(&mut out, ">");
            } else {
                break;
            }
        }
        if prev_offset > offset {
            i += 1;
            continue;
        }
        if prev_offset < offset {
            append_escaped_string(&mut out, &su, prev_offset, offset, 0, true);
        }
        let span = match span {
            Some(s) => s,
            None => break,
        };
        let span_end = span.last_char as usize + 1;
        let tag = &span.tag;
        let tag_end = tag.find(';').unwrap_or(tag.len());
        if tag_end == 0 {
            i += 1;
            continue;
        }
        out.push('<' as u16);
        push_ascii(&mut out, &tag[..tag_end]);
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
                push_ascii(&mut out, &attr[..value_start]);
                out.push('"' as u16);
                if value_start < attr.len() {
                    let attr_units: Vec<u16> = attr[value_start..].encode_utf16().collect();
                    append_tag_attribute_value(&mut out, &attr_units);
                }
                out.push('"' as u16);
            }
        }
        if offset == span_end {
            push_ascii(&mut out, "/>");
            i += 1;
            continue;
        }
        out.push('>' as u16);
        stack.push(span);
        i += 1;
    }
    String::from_utf16_lossy(&out)
}
fn split_tag_attrs(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut ci = 0;
    while ci < chars.len() {
        if chars[ci].1 == ';' {
            let sep = chars[ci].0;
            let mut j = ci + 1;
            if j < chars.len() && (chars[j].1.is_alphabetic() || chars[j].1 == '_') {
                j += 1;
                while j < chars.len()
                    && (chars[j].1.is_alphanumeric()
                        || chars[j].1 == '_'
                        || chars[j].1 == '.'
                        || chars[j].1 == '-')
                {
                    j += 1;
                }
                if j < chars.len() && chars[j].1 == '=' {
                    parts.push(s[start..sep].to_string());
                    start = sep + 1;
                }
            }
        }
        ci += 1;
    }
    parts.push(s[start..].to_string());
    parts
}
fn append_escaped_str(out: &mut String, s: &str, attr_type: u32, styled: bool) {
    let offset = out.len();
    let len = s.encode_utf16().count();
    let mut quote = false;
    let mut prev: u32 = 0;
    let mut prev2: u32 = 0;
    let mut i = 0usize;
    for ch in s.chars() {
        let ch32 = ch as u32;
        if ch32 == '\n' as u32 {
            if attr_type != 0 {
                out.push_str("\\n");
            } else {
                out.push(ch);
                quote = true;
            }
        } else if ch32 == '\t' as u32 {
            out.push_str("\\t");
        } else if is_printable_u32(ch32) {
            if ch == '\\' {
                out.push(ch);
                out.push(ch);
            } else if attr_type == 0 {
                if ch == ' ' {
                    if prev == ' ' as u32 || (!styled && (i == 0 || i == len - 1)) {
                        quote = true;
                    }
                    out.push(ch);
                } else if ch == '\'' {
                    quote = true;
                    out.push(ch);
                } else if ch == '"' {
                    out.push('\\');
                    out.push(ch);
                } else if ch == '&' {
                    out.push_str("&amp;");
                } else if ch == '<' {
                    out.push_str("&lt;");
                } else if ch == '>' && prev == ']' as u32 && prev2 == ']' as u32 {
                    out.push_str("&gt;");
                } else {
                    out.push(ch);
                }
            } else {
                out.push(ch);
            }
        } else if ch32 > 0xFFFF {
            out.push(ch);
        } else {
            if ch32 == 0 && i == len.saturating_sub(1) {
                break;
            }
            push_hex_escape(out, ch32);
        }
        prev2 = prev;
        prev = ch32;
        i += ch.len_utf16();
    }
    if quote {
        out.insert(offset, '"');
        out.push('"');
    }
}
fn encode_raw_string(s: &str, attr_type: u32) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    encode_raw_string_into(s, attr_type, &mut out);
    out
}
fn encode_raw_string_into(s: &str, attr_type: u32, out: &mut String) {
    if s.is_empty() {
        return;
    }
    let start = out.len();
    append_escaped_str(out, s, attr_type, false);
    let ambiguous = {
        let encoded = &out[start..];
        !encoded.starts_with('"') && is_ambiguous_string(encoded, attr_type)
    };
    if ambiguous {
        out.insert(start, '\\');
    }
}
fn append_escaped_string(
    out: &mut Vec<u16>,
    su: &[u16],
    start: usize,
    end: usize,
    attr_type: u32,
    styled: bool,
) {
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
                push_ascii(out, "\\n");
            } else {
                out.push(ch);
                quote = true;
            }
        } else if ch32 == '\t' as u32 {
            push_ascii(out, "\\t");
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
                    push_ascii(out, "&amp;");
                } else if ch32 == '<' as u32 {
                    push_ascii(out, "&lt;");
                } else if ch32 == '>' as u32 && prev == ']' as u16 && prev2 == ']' as u16 {
                    push_ascii(out, "&gt;");
                } else {
                    out.push(ch);
                }
            } else {
                out.push(ch);
            }
        } else {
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
            if ch32 == 0 && i == len - 1 {
                break;
            }
            push_hex_escape_u16(out, ch32);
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
pub(crate) fn is_printable_u32(c: u32) -> bool {
    (0x20..=0x7E).contains(&c)
        || (0xA0..=0xD7FF).contains(&c)
        || (0xE000..=0xFDCF).contains(&c)
        || (0xFDF0..=0xFFFD).contains(&c)
}
fn is_ambiguous_string(text: &str, attr_type: u32) -> bool {
    let Some(first) = text.chars().next() else {
        return false;
    };
    if first == '@' {
        if text == "@null" || text == "@empty" {
            return true;
        }
        return text[1..].contains('/');
    }
    if first == '?' {
        return text.len() > 1;
    }
    if attr_type == 0 {
        return false;
    }
    if first == '#' {
        if (attr_type & ATTR_TYPE_COLOR) != 0 {
            if parse_color(text).is_some() {
                return true;
            }
        }
        return false;
    }
    if (attr_type & ATTR_TYPE_INTEGER) != 0 {
        if parse_int(text).is_some() {
            return true;
        }
    }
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
            if parse_float(&text[..text.len() - suffix_len]).is_some() {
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
            push_ascii(out, "&#xA;");
        } else if c == '\r' as u32 {
            push_ascii(out, "&#xD;");
        } else if c == '\t' as u32 {
            push_ascii(out, "&#x9;");
        } else if c == '"' as u32 {
            push_ascii(out, "&quot;");
        } else if c == '&' as u32 {
            push_ascii(out, "&amp;");
        } else if c == '<' as u32 {
            push_ascii(out, "&lt;");
        } else if c == '>' as u32 && prev == ']' as u16 && prev2 == ']' as u16 {
            push_ascii(out, "&gt;");
        } else {
            out.push(ch);
        }
        prev2 = prev;
        prev = ch;
    }
}
pub fn normalize_format_specifiers(s: &str) -> String {
    if !s.as_bytes().contains(&b'%') {
        return s.to_string();
    }
    let (sequential, positional) = find_format_specifiers(s);
    if sequential.is_empty() || sequential.len() + positional.len() < 2 {
        return s.to_string();
    }
    let u: Vec<u16> = s.encode_utf16().collect();
    let len = u.len();
    let mut out: Vec<u16> = Vec::new();
    let mut i = 0usize;
    let mut count = 0usize;
    for j in sequential {
        if j == len - 1 {
            break;
        }
        if u[j + 1] == '<' as u16 {
            continue;
        }
        let end = j + 1;
        out.extend_from_slice(&u[i..end]);
        count += 1;
        out.extend(count.to_string().encode_utf16());
        out.push('$' as u16);
        i = end;
    }
    out.extend_from_slice(&u[i..]);
    String::from_utf16_lossy(&out)
}
pub fn find_format_specifiers(s: &str) -> (Vec<usize>, Vec<usize>) {
    let mut sequential = Vec::new();
    let mut positional = Vec::new();
    if !s.as_bytes().contains(&b'%') {
        return (sequential, positional);
    }
    let u: Vec<u16> = s.encode_utf16().collect();
    let len = u.len();
    let mut j = 0usize;
    while j < len {
        let Some(rel) = u[j..].iter().position(|&c| c == '%' as u16) else {
            break;
        };
        let i = j + rel;
        j = i + 1;
        if j == len {
            sequential.push(i);
            break;
        }
        let mut ch = u[j];
        j += 1;
        if ch == '%' as u16 || ch == 'n' as u16 {
            continue;
        }
        if (0x30..=0x39).contains(&(ch as u32)) && j < len {
            loop {
                ch = u[j];
                j += 1;
                if !((0x30..=0x39).contains(&(ch as u32)) && j < len) {
                    break;
                }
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
pub fn parse_int(text: &str) -> Option<i32> {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 {
        return None;
    }
    let negative = chars[0] == '-';
    let mut i = 0;
    if negative || chars[0] == '+' {
        i = 1;
        if i == len {
            return None;
        }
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
    Some(if negative {
        (-value) as i32
    } else {
        value as i32
    })
}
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
