use super::model::*;
pub struct SmaliWriter {
    pub buf: String,
    indent_level: usize,
    beginning_of_line: bool,
    pub class_context: Option<String>,
}
impl SmaliWriter {
    pub fn new() -> SmaliWriter {
        SmaliWriter {
            buf: String::new(),
            indent_level: 0,
            beginning_of_line: true,
            class_context: None,
        }
    }
    pub fn with_class_context(class_context: Option<String>) -> SmaliWriter {
        SmaliWriter {
            buf: String::new(),
            indent_level: 0,
            beginning_of_line: true,
            class_context,
        }
    }
    pub fn write_str(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let Some(mut pos) = s.find('\n') else {
            self.write_line(s);
            return;
        };
        let mut start = 0usize;
        loop {
            self.write_line(&s[start..pos]);
            self.buf.push('\n');
            self.beginning_of_line = true;
            start = pos + 1;
            match s[start..].find('\n') {
                Some(next) => pos = start + next,
                None => break,
            }
        }
        self.write_line(&s[start..]);
    }
    fn write_line(&mut self, line: &str) {
        if self.beginning_of_line && !line.is_empty() {
            self.write_indent();
            self.beginning_of_line = false;
        }
        self.buf.push_str(line);
    }
    #[allow(clippy::should_implement_trait)]
    fn push_str(&mut self, s: &str) {
        self.write_str(s);
    }
    fn push(&mut self, c: char) {
        self.write_char(c);
    }
    pub fn write_char(&mut self, c: char) {
        if c == '\n' {
            self.buf.push('\n');
            self.beginning_of_line = true;
        } else {
            if self.beginning_of_line {
                self.write_indent();
                self.beginning_of_line = false;
            }
            self.buf.push(c);
        }
    }
    fn write_indent(&mut self) {
        const SP: &str = "                                                                ";
        let mut n = self.indent_level;
        while n > SP.len() {
            self.buf.push_str(SP);
            n -= SP.len();
        }
        self.buf.push_str(&SP[..n]);
    }
    fn write_hex4_escape(&mut self, value: u16) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut buf = [b'\\', b'u', b'0', b'0', b'0', b'0'];
        let v = value as u32;
        buf[2] = HEX[((v >> 12) & 0xf) as usize];
        buf[3] = HEX[((v >> 8) & 0xf) as usize];
        buf[4] = HEX[((v >> 4) & 0xf) as usize];
        buf[5] = HEX[(v & 0xf) as usize];
        let text = std::str::from_utf8(&buf).unwrap();
        self.write_line(text);
    }
    pub fn indent(&mut self, n: usize) {
        self.indent_level = self.indent_level.saturating_add(n);
    }
    pub fn deindent(&mut self, n: usize) {
        self.indent_level = self.indent_level.saturating_sub(n);
    }
    pub fn write_unsigned_long_as_hex(&mut self, value: u64) {
        if value == 0 {
            self.write_line("0");
            return;
        }
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut buf = [0u8; 16];
        let mut i = 16;
        let mut v = value;
        while v != 0 {
            i -= 1;
            buf[i] = HEX[(v & 0xf) as usize];
            v >>= 4;
        }
        let text = std::str::from_utf8(&buf[i..]).unwrap();
        self.write_line(text);
    }
    fn write_i64_as_dec(&mut self, value: i64) {
        let mut buf = [0u8; 24];
        let mut i = 24;
        let neg = value < 0;
        let mut n = if neg { value.wrapping_neg() as u64 } else { value as u64 };
        loop {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        if neg {
            i -= 1;
            buf[i] = b'-';
        }
        let text = std::str::from_utf8(&buf[i..]).unwrap();
        self.write_line(text);
    }
    pub fn write_signed_int_as_dec(&mut self, value: i32) {
        self.write_i64_as_dec(value as i64);
    }
    pub fn write_unsigned_int_as_dec(&mut self, value: u32) {
        self.write_i64_as_dec(value as i64);
    }
    pub fn write_signed_int_or_long_to(&mut self, val: i64) {
        if val < 0 {
            self.push_str("-0x");
            let mag = (val as i128).unsigned_abs() as u64;
            self.write_unsigned_long_as_hex(mag);
            if val < i32::MIN as i64 {
                self.push('L');
            }
        } else {
            self.push_str("0x");
            self.write_unsigned_long_as_hex(val as u64);
            if val > i32::MAX as i64 {
                self.push('L');
            }
        }
    }
    pub fn write_type(&mut self, type_: &str) {
        let bytes = type_.as_bytes();
        let mut i = 0usize;
        loop {
            let Some(&b) = bytes.get(i) else { return };
            if b == b'L' {
                self.write_class(&type_[i..]);
                return;
            }
            if b < 0x80 {
                self.write_char(b as char);
                if b != b'[' {
                    return;
                }
                i += 1;
            } else {
                let s = &type_[i..];
                let c = s.chars().next().unwrap();
                self.write_char(c);
                if c != '[' {
                    return;
                }
                i += c.len_utf8();
            }
        }
    }
    pub fn write_class(&mut self, type_: &str) {
        let bytes = type_.as_bytes();
        if bytes.iter().all(|&b| {
            b.is_ascii_alphanumeric() || matches!(b, b'$' | b'-' | b'_' | b'/' | b';' | b'L')
        }) && bytes.starts_with(b"L")
        {
            self.write_line(type_);
            return;
        }
        self.push('L');
        let mut start = 1usize;
        let mut needs_quoting = false;
        for (i, c) in type_.char_indices() {
            if c == '/' {
                let name = &type_[start..i];
                self.write_simple_name_quoted(name, needs_quoting);
                self.push('/');
                needs_quoting = false;
                start = i + c.len_utf8();
            } else if c == ';' {
                let name = &type_[start..i];
                self.write_simple_name_quoted(name, needs_quoting);
                self.push(';');
                break;
            } else if c == '.' || c == '[' || c == '\0' {
                self.push(c);
            } else if is_quoted_simple_name_char(c) {
                needs_quoting = true;
            }
        }
    }
    pub fn write_type_idx(&mut self, dex: &Dex, idx: u16) {
        if let Some((sidx, s)) = dex.type_string(idx) {
            if dex.string_flag(sidx, SF_CLEAN_TYPE) {
                self.write_line(s);
                return;
            }
            self.write_type(s);
        }
    }
    pub fn write_simple_name_idx(&mut self, dex: &Dex, idx: u32) {
        if dex.string_flag(idx, SF_CLEAN_SIMPLE) {
            self.write_line(dex.string_or_empty(idx));
            return;
        }
        self.write_simple_name(dex.string_or_empty(idx));
    }
    pub fn write_method_name_idx(&mut self, dex: &Dex, idx: u32) {
        if dex.string_flag(idx, SF_CLEAN_METHOD) {
            self.write_line(dex.string_or_empty(idx));
            return;
        }
        self.write_method_name(dex.string_or_empty(idx));
    }
    pub fn write_simple_name(&mut self, name: &str) {
        if is_clean_simple_name(name.as_bytes(), false) {
            self.write_line(name);
            return;
        }
        let needs_quoting = validate_and_check_quoting(name, false);
        self.write_simple_name_quoted(name, needs_quoting);
    }
    pub fn write_method_name(&mut self, name: &str) {
        if name == "<init>" || name == "<clinit>" {
            self.write_line(name);
            return;
        }
        if is_clean_simple_name(name.as_bytes(), true) {
            self.write_line(name);
            return;
        }
        let needs_quoting = validate_and_check_quoting(name, true);
        self.write_simple_name_quoted(name, needs_quoting);
    }
    pub fn write_simple_name_quoted(&mut self, name: &str, quoted: bool) {
        if !quoted {
            self.push_str(name);
            return;
        }
        self.push('`');
        for c in name.chars() {
            match c {
                '\u{8}' => self.push_str("\\b"),
                '\t' => self.push_str("\\t"),
                '\n' => self.push_str("\\n"),
                '\u{c}' => self.push_str("\\f"),
                '\r' => self.push_str("\\r"),
                '`' => self.push_str("\\`"),
                '\\' => self.push_str("\\\\"),
                _ => {
                    let cv = c as u32;
                    if cv < 0x20 || (0x7F..=0x9F).contains(&cv) {
                        self.write_hex4_escape(cv as u16);
                    } else {
                        self.push(c);
                    }
                }
            }
        }
        self.push('`');
    }
    pub fn write_quoted_string(&mut self, s: &str) {
        if s.as_bytes().iter().all(|&b| {
            (0x20..0x7f).contains(&b) && b != b'\'' && b != b'"' && b != b'\\'
        }) {
            self.push('"');
            self.write_line(s);
            self.push('"');
            return;
        }
        self.push('"');
        for c in s.chars() {
            let cv = c as u32;
            if (0x20..0x7F).contains(&cv) {
                if c == '\'' || c == '"' || c == '\\' {
                    self.push('\\');
                }
                self.push(c);
            } else if cv <= 0x7F {
                match c {
                    '\n' => self.write_line("\\n"),
                    '\r' => self.write_line("\\r"),
                    '\t' => self.write_line("\\t"),
                    _ => self.write_hex4_escape(cv as u16),
                }
            } else {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    self.write_hex4_escape(*unit);
                }
            }
        }
        self.push('"');
    }
    pub fn write_field_descriptor(&mut self, dex: &Dex, field_idx: u16) {
        if let Some(f) = dex.field(field_idx) {
            if Some(dex.type_str(f.class)) == self.class_context.as_deref() {
                self.write_short_field_descriptor(dex, field_idx);
            } else {
                self.write_type_idx(dex, f.class);
                self.push_str("->");
                self.write_simple_name_idx(dex, f.name);
                self.push(':');
                self.write_type_idx(dex, f.type_);
            }
        }
    }
    pub fn write_short_field_descriptor(&mut self, dex: &Dex, field_idx: u16) {
        if let Some(f) = dex.field(field_idx) {
            self.write_simple_name_idx(dex, f.name);
            self.push(':');
            self.write_type_idx(dex, f.type_);
        }
    }
    pub fn write_method_descriptor(&mut self, dex: &Dex, method_idx: u16) {
        if let Some(m) = dex.method(method_idx) {
            if Some(dex.type_str(m.class)) == self.class_context.as_deref() {
                self.write_short_method_descriptor(dex, method_idx);
            } else {
                self.write_type_idx(dex, m.class);
                self.push_str("->");
                self.write_method_name_idx(dex, m.name);
                self.push('(');
                if let Some(p) = dex.proto(m.proto) {
                    for &pt in &p.params {
                        self.write_type_idx(dex, pt);
                    }
                    self.push(')');
                    self.write_type_idx(dex, p.return_type);
                } else {
                    self.push(')');
                }
            }
        }
    }
    pub fn write_short_method_descriptor(&mut self, dex: &Dex, method_idx: u16) {
        if let Some(m) = dex.method(method_idx) {
            self.write_method_name_idx(dex, m.name);
            self.push('(');
            if let Some(p) = dex.proto(m.proto) {
                for &pt in &p.params {
                    self.write_type_idx(dex, pt);
                }
                self.push(')');
                self.write_type_idx(dex, p.return_type);
            } else {
                self.push(')');
            }
        }
    }
    pub fn write_method_proto_descriptor(&mut self, dex: &Dex, proto_idx: u16) {
        self.push('(');
        if let Some(p) = dex.proto(proto_idx) {
            for &pt in &p.params {
                self.write_type_idx(dex, pt);
            }
            self.push(')');
            self.write_type_idx(dex, p.return_type);
        } else {
            self.push(')');
        }
    }
    pub fn write_method_handle(&mut self, dex: &Dex, handle_idx: u16) {
        if let Some(h) = dex.method_handles.get(handle_idx as usize) {
            let kind = match h.kind {
                0x01 => "instance-get",
                0x02 => "instance-put",
                0x03 => "static-get",
                0x04 => "static-put",
                0x05 => "invoke-static",
                0x06 => "invoke-instance",
                0x07 => "invoke-constructor",
                _ => "unknown",
            };
            self.push_str(kind);
            self.push('@');
            if h.is_field {
                self.write_field_descriptor(dex, h.field_or_method);
            } else {
                self.write_method_descriptor(dex, h.field_or_method);
            }
        }
    }
    pub fn write_call_site(&mut self, dex: &Dex, cs_idx: u16) {
        if let Some(cs) = dex.call_sites.get(cs_idx as usize) {
            self.write_simple_name(&cs.name);
            self.push('(');
            self.write_quoted_string(&cs.method_name);
            self.push_str(", ");
            self.write_method_proto_descriptor(dex, cs.proto);
            for v in &cs.extra_args {
                self.push_str(", ");
                self.write_encoded_value(dex, v);
            }
            self.push_str(")@");
            if let Some(h) = dex.method_handles.get(cs.method_handle as usize) {
                if !h.is_field {
                    self.write_method_descriptor(dex, h.field_or_method);
                }
            }
        }
    }
    pub fn write_encoded_value(&mut self, dex: &Dex, value: &EncodedValue) {
        match value {
            EncodedValue::Boolean(b) => self.push_str(if *b { "true" } else { "false" }),
            EncodedValue::Byte(v) => self.write_integral_value(*v as i64, Some('t')),
            EncodedValue::Short(v) => self.write_integral_value(*v as i64, Some('s')),
            EncodedValue::Int(v) => self.write_integral_value(*v as i64, None),
            EncodedValue::Long(v) => self.write_integral_value(*v, Some('L')),
            EncodedValue::Char(v) => self.write_char_encoded_value(*v),
            EncodedValue::Float(v) => {
                self.push_str(&super::res::java_float_to_string(*v));
                self.push('f');
            }
            EncodedValue::Double(v) => {
                self.push_str(&super::res::java_double_to_string(*v));
            }
            EncodedValue::Annotation(a) => {
                self.push_str(".subannotation ");
                self.write_type_idx(dex, a.type_);
                self.push('\n');
                self.write_annotation_elements(dex, &a.elements);
                self.push_str(".end subannotation");
            }
            EncodedValue::Array(values) => {
                self.push('{');
                if values.is_empty() {
                    self.push('}');
                    return;
                }
                self.push('\n');
                self.indent(4);
                let mut first = true;
                for v in values {
                    if !first {
                        self.push_str(",\n");
                    }
                    first = false;
                    self.write_encoded_value(dex, v);
                }
                self.deindent(4);
                self.push_str("\n}");
            }
            EncodedValue::String(s) => {
                self.write_quoted_dex_string(dex, *s);
            }
            EncodedValue::Field(f) => self.write_field_descriptor(dex, *f),
            EncodedValue::Enum(f) => {
                self.push_str(".enum ");
                self.write_field_descriptor(dex, *f);
            }
            EncodedValue::Method(m) => self.write_method_descriptor(dex, *m),
            EncodedValue::Type(t) => self.write_type_idx(dex, *t),
            EncodedValue::MethodProto(p) => self.write_method_proto_descriptor(dex, *p),
            EncodedValue::MethodHandle(h) => self.write_method_handle(dex, *h),
            EncodedValue::Null => self.push_str("null"),
        }
    }
    fn write_integral_value(&mut self, value: i64, suffix: Option<char>) {
        if value < 0 {
            self.push_str("-0x");
            let mag = (value as i128).unsigned_abs() as u64;
            self.write_unsigned_long_as_hex(mag);
        } else {
            self.push_str("0x");
            self.write_unsigned_long_as_hex(value as u64);
        }
        if let Some(c) = suffix {
            self.push(c);
        }
    }
    fn write_char_encoded_value(&mut self, c: u16) {
        if (0x20..0x7F).contains(&c) {
            let ch = char::from_u32(c as u32).unwrap_or(' ');
            self.push('\'');
            if ch == '\'' || ch == '"' || ch == '\\' {
                self.push('\\');
            }
            self.push(ch);
            self.push('\'');
            return;
        }
        match c {
            0x0A => {
                self.push_str("'\\n'");
                return;
            }
            0x0D => {
                self.push_str("'\\r'");
                return;
            }
            0x09 => {
                self.push_str("'\\t'");
                return;
            }
            _ => {}
        }
        self.push('\'');
        self.write_hex4_escape(c);
        self.push('\'');
    }
    pub fn write_quoted_string_units(&mut self, units: &[u16]) {
        self.push('"');
        for &u in units {
            let cv = u as u32;
            if (0x20..0x7F).contains(&cv) {
                let c = cv as u8 as char;
                if c == '\'' || c == '"' || c == '\\' {
                    self.push('\\');
                }
                self.push(c);
            } else if cv <= 0x7F {
                match cv {
                    0x0A => self.write_line("\\n"),
                    0x0D => self.write_line("\\r"),
                    0x09 => self.write_line("\\t"),
                    _ => self.write_hex4_escape(cv as u16),
                }
            } else {
                self.write_hex4_escape(cv as u16);
            }
        }
        self.push('"');
    }
    pub fn write_quoted_dex_string(&mut self, dex: &Dex, index: u32) {
        if let Some(units) = dex.utf16_overrides.get(&index) {
            self.write_quoted_string_units(units);
        } else if dex.string_flag(index, SF_CLEAN_QUOTED) {
            self.push('"');
            self.write_line(dex.string_or_empty(index));
            self.push('"');
        } else {
            self.write_quoted_string(dex.string_or_empty(index));
        }
    }
    pub fn write_annotation_elements(&mut self, dex: &Dex, elements: &[AnnotationElement]) {
        self.indent(4);
        for el in elements {
            self.write_simple_name_idx(dex, el.name);
            self.push_str(" = ");
            self.write_encoded_value(dex, &el.value);
            self.push('\n');
        }
        self.deindent(4);
    }
}
fn is_clean_simple_name(bytes: &[u8], is_method_name: bool) -> bool {
    bytes.iter().all(|&b| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'$' | b'-' | b'_')
            || (is_method_name && (b == b'<' || b == b'>'))
    })
}
fn is_invalid_unqualified_name_char(c: char) -> bool {
    c == '.' || c == ';' || c == '[' || c == '/' || c == '\0'
}
fn is_quoted_simple_name_char(c: char) -> bool {
    if c.is_ascii_uppercase()
        || c.is_ascii_lowercase()
        || c.is_ascii_digit()
        || c == '$'
        || c == '-'
        || c == '_'
    {
        return false;
    }
    let cv0 = c as u32;
    if c == ' '
        || cv0 == 0x1680
        || (0x2000..=0x200B).contains(&cv0)
        || cv0 == 0x202F
        || cv0 == 0x205F
    {
        return true;
    }
    let cv = c as u32;
    !((0xA1..=0x1FFF).contains(&cv)
        || (0x2010..=0x2027).contains(&cv)
        || (0x2030..=0xD7FF).contains(&cv)
        || (0xE000..=0xFFEF).contains(&cv))
}
fn validate_and_check_quoting(name: &str, is_method_name: bool) -> bool {
    let mut needs_quoting = false;
    for c in name.chars() {
        if is_invalid_unqualified_name_char(c) || (is_method_name && (c == '<' || c == '>')) {
            return true;
        }
        if is_quoted_simple_name_char(c) {
            needs_quoting = true;
        }
    }
    needs_quoting
}
