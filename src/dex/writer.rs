// Smali text writer, ported from baksmali's BaksmaliWriter + DexFormattedWriter +
// IndentingWriter.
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

    /// Correct IndentingWriter.write(String) port.
    pub fn write_str(&mut self, s: &str) {
        let mut start = 0usize;
        let bytes = s.as_bytes();
        let mut pos = 0usize;
        while pos < bytes.len() {
            if bytes[pos] == b'\n' {
                self.write_line(&s[start..pos]);
                self.buf.push('\n');
                self.beginning_of_line = true;
                pos += 1;
                start = pos;
            } else {
                pos += 1;
            }
        }
        self.write_line(&s[start..]);
    }

    fn write_line(&mut self, line: &str) {
        if self.beginning_of_line && !line.is_empty() {
            for _ in 0..self.indent_level {
                self.buf.push(' ');
            }
            self.beginning_of_line = false;
        }
        self.buf.push_str(line);
    }

    /// All writer methods route through the indent-aware write_str/write_char.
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
                for _ in 0..self.indent_level {
                    self.buf.push(' ');
                }
                self.beginning_of_line = false;
            }
            self.buf.push(c);
        }
    }

    pub fn indent(&mut self, n: usize) {
        self.indent_level = self.indent_level.saturating_add(n);
    }

    pub fn deindent(&mut self, n: usize) {
        self.indent_level = self.indent_level.saturating_sub(n);
    }

    // -----------------------------------------------------------------------
    // Literal formatting
    // -----------------------------------------------------------------------

    pub fn write_unsigned_long_as_hex(&mut self, value: u64) {
        if value == 0 {
            self.push('0');
        } else {
            let hex = format!("{:x}", value);
            self.push_str(&hex);
        }
    }

    pub fn write_signed_int_as_dec(&mut self, value: i32) {
        self.push_str(&value.to_string());
    }

    pub fn write_unsigned_int_as_dec(&mut self, value: u32) {
        // Java writeUnsignedIntAsDec treats the value as unsigned 32-bit.
        self.push_str(&(value as u64).to_string());
    }

    pub fn write_signed_int_or_long_to(&mut self, val: i64) {
        if val < 0 {
            self.push_str("-0x");
            // -value as unsigned magnitude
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

    // -----------------------------------------------------------------------
    // Types / names
    // -----------------------------------------------------------------------

    /// writeType: 'L...' class, '[..' array, primitives.
    pub fn write_type(&mut self, type_: &str) {
        for (i, c) in type_.char_indices() {
            if c == 'L' {
                self.write_class(&type_[i..]);
                return;
            } else if c == '[' {
                self.push(c);
            } else if matches!(c, 'Z' | 'B' | 'S' | 'C' | 'I' | 'J' | 'F' | 'D' | 'V') {
                self.push(c);
                return;
            } else {
                // Java throws; we write it raw to be lenient.
                self.push(c);
                return;
            }
        }
    }

    /// writeClass with simple name quoting (BaksmaliWriter).
    pub fn write_class(&mut self, type_: &str) {
        self.push('L');
        let chars: Vec<(usize, char)> = type_.char_indices().collect();
        let mut start = 1usize;
        let mut i = 0usize;
        let mut needs_quoting = false;
        let mut wrote_end = false;
        while i < chars.len() {
            let (idx, c) = chars[i];
            let _ = idx;
            if c == '/' {
                let name = &type_[start..chars[i].0];
                self.write_simple_name_quoted(name, needs_quoting);
                self.push('/');
                needs_quoting = false;
                start = chars[i].0 + c.len_utf8();
            } else if c == ';' {
                let name = &type_[start..chars[i].0];
                self.write_simple_name_quoted(name, needs_quoting);
                self.push(';');
                wrote_end = true;
                break;
            } else if c == '.' || c == '[' || c == '\0' {
                // Java throws; lenient.
                self.push(c);
            } else if (c as u32) >= 0xD800 && (c as u32) < 0xDC00 {
                // high surrogate: skip pair
                i += 1;
            } else if (c as u32) >= 0xDC00 && (c as u32) < 0xE000 {
                // low surrogate alone: skip
            } else if is_quoted_simple_name_char(c) {
                needs_quoting = true;
            }
            i += 1;
        }
        let _ = wrote_end;
    }

    /// writeSimpleName (validating + quoting).
    pub fn write_simple_name(&mut self, name: &str) {
        let needs_quoting = validate_and_check_quoting(name, false);
        self.write_simple_name_quoted(name, needs_quoting);
    }

    /// writeMethodName.
    pub fn write_method_name(&mut self, name: &str) {
        if name == "<init>" || name == "<clinit>" {
            self.push_str(name);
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
                        self.push_str(&format!("\\u{:04x}", cv));
                    } else {
                        self.push(c);
                    }
                }
            }
        }
        self.push('`');
    }

    pub fn write_quoted_string(&mut self, s: &str) {
        self.push('"');
        let chars: Vec<char> = s.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            let cv = c as u32;
            if (0x20..0x7F).contains(&cv) {
                if c == '\'' || c == '"' || c == '\\' {
                    self.push('\\');
                }
                self.push(c);
            } else if cv <= 0x7F {
                match c {
                    '\n' => self.push_str("\\n"),
                    '\r' => self.push_str("\\r"),
                    '\t' => self.push_str("\\t"),
                    _ => self.push_str(&format!("\\u{:04x}", cv)),
                }
            } else {
                // Java writes per UTF-16 code unit.
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    self.push_str(&format!("\\u{:04x}", *unit as u32));
                }
            }
            i += 1;
        }
        self.push('"');
    }
    // -----------------------------------------------------------------------
    // References
    // -----------------------------------------------------------------------

    pub fn write_field_descriptor(&mut self, dex: &Dex, field_idx: u16) {
        if let Some(f) = dex.field(field_idx) {
            if Some(dex.type_str(f.class)) == self.class_context.as_deref() {
                self.write_short_field_descriptor(dex, field_idx);
            } else {
                self.write_type(dex.type_str(f.class));
                self.push_str("->");
                self.write_simple_name(dex.string_or_empty(f.name));
                self.push(':');
                self.write_type(dex.type_str(f.type_));
            }
        }
    }

    pub fn write_short_field_descriptor(&mut self, dex: &Dex, field_idx: u16) {
        if let Some(f) = dex.field(field_idx) {
            self.write_simple_name(dex.string_or_empty(f.name));
            self.push(':');
            self.write_type(dex.type_str(f.type_));
        }
    }

    pub fn write_method_descriptor(&mut self, dex: &Dex, method_idx: u16) {
        if let Some(m) = dex.method(method_idx) {
            if Some(dex.type_str(m.class)) == self.class_context.as_deref() {
                self.write_short_method_descriptor(dex, method_idx);
            } else {
                self.write_type(dex.type_str(m.class));
                self.push_str("->");
                self.write_method_name(dex.string_or_empty(m.name));
                self.push('(');
                if let Some(p) = dex.proto(m.proto) {
                    for &pt in &p.params {
                        self.write_type(dex.type_str(pt));
                    }
                }
                self.push(')');
                if let Some(p) = dex.proto(m.proto) {
                    self.write_type(dex.type_str(p.return_type));
                }
            }
        }
    }

    pub fn write_short_method_descriptor(&mut self, dex: &Dex, method_idx: u16) {
        if let Some(m) = dex.method(method_idx) {
            self.write_method_name(dex.string_or_empty(m.name));
            self.push('(');
            if let Some(p) = dex.proto(m.proto) {
                for &pt in &p.params {
                    self.write_type(dex.type_str(pt));
                }
            }
            self.push(')');
            if let Some(p) = dex.proto(m.proto) {
                self.write_type(dex.type_str(p.return_type));
            }
        }
    }

    pub fn write_method_proto_descriptor(&mut self, dex: &Dex, proto_idx: u16) {
        self.push('(');
        if let Some(p) = dex.proto(proto_idx) {
            for &pt in &p.params {
                self.write_type(dex.type_str(pt));
            }
        }
        self.push(')');
        if let Some(p) = dex.proto(proto_idx) {
            self.write_type(dex.type_str(p.return_type));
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

    // -----------------------------------------------------------------------
    // Encoded values (BaksmaliWriter versions)
    // -----------------------------------------------------------------------

    pub fn write_encoded_value(&mut self, dex: &Dex, value: &EncodedValue) {
        match value {
            EncodedValue::Boolean(b) => self.push_str(if *b { "true" } else { "false" }),
            EncodedValue::Byte(v) => self.write_integral_value(*v as i64, Some('t')),
            EncodedValue::Short(v) => self.write_integral_value(*v as i64, Some('s')),
            EncodedValue::Int(v) => self.write_integral_value(*v as i64, None),
            EncodedValue::Long(v) => self.write_integral_value(*v, Some('L')),
            EncodedValue::Char(v) => self.write_char_encoded_value(*v),
            EncodedValue::Float(v) => {
                self.push_str(&java_float_to_string(*v));
                self.push('f');
            }
            EncodedValue::Double(v) => {
                self.push_str(&java_double_to_string(*v));
            }
            EncodedValue::Annotation(a) => {
                self.push_str(".subannotation ");
                self.write_type(dex.type_str(a.type_));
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
            EncodedValue::Type(t) => self.write_type(dex.type_str(*t)),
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
        self.push_str(&format!("\\u{:04x}", c));
        self.push('\'');
    }

    /// writeQuotedString over raw UTF-16 units (Java String semantics).
    pub fn write_quoted_string_units(&mut self, units: &[u16]) {
        self.push('"');
        for &u in units {
            let cv = u as u32;
            if (0x20..0x7F).contains(&cv) {
                let c = char::from_u32(cv).unwrap();
                if c == '\'' || c == '"' || c == '\\' {
                    self.push('\\');
                }
                self.push(c);
            } else if cv <= 0x7F {
                match cv {
                    0x0A => self.push_str("\\n"),
                    0x0D => self.push_str("\\r"),
                    0x09 => self.push_str("\\t"),
                    _ => self.push_str(&format!("\\u{:04x}", cv)),
                }
            } else {
                self.push_str(&format!("\\u{:04x}", cv));
            }
        }
        self.push('"');
    }

    /// writeQuotedString for a dex string (uses the UTF-16 override when present).
    pub fn write_quoted_dex_string(&mut self, dex: &Dex, index: u32) {
        if let Some(units) = dex.utf16_overrides.get(&index) {
            self.write_quoted_string_units(units);
        } else {
            self.write_quoted_string(dex.string_or_empty(index));
        }
    }

    pub fn write_annotation_elements(&mut self, dex: &Dex, elements: &[AnnotationElement]) {
        self.indent(4);
        for el in elements {
            self.write_simple_name(dex.string_or_empty(el.name));
            self.push_str(" = ");
            self.write_encoded_value(dex, &el.value);
            self.push('\n');
        }
        self.deindent(4);
    }
}

fn is_invalid_unqualified_name_char(c: char) -> bool {
    c == '.' || c == ';' || c == '[' || c == '/' || c == '\0'
}

fn is_quoted_simple_name_char(c: char) -> bool {
    if c.is_ascii_uppercase() || c.is_ascii_lowercase() || c.is_ascii_digit() || c == '$' || c == '-' || c == '_' {
        return false;
    }
    let cv0 = c as u32;
    if c == ' ' || cv0 == 0x1680 || (0x2000..=0x200B).contains(&cv0) || cv0 == 0x202F || cv0 == 0x205F {
        // Character.SPACE_SEPARATOR approximation (Java uses the Unicode category;
        // the common space chars are 0x20 and 0x2000-0x200B range).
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
    let chars: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_invalid_unqualified_name_char(c) || (is_method_name && (c == '<' || c == '>')) {
            // Java throws; lenient: quote it.
            return true;
        }
        if (c as u32) >= 0xD800 && (c as u32) < 0xDC00 {
            if i + 1 >= chars.len() {
                return true;
            }
            i += 2;
            continue;
        }
        if (c as u32) >= 0xDC00 && (c as u32) < 0xE000 {
            return true;
        }
        if is_quoted_simple_name_char(c) {
            needs_quoting = true;
        }
        i += 1;
    }
    needs_quoting
}

/// Java Float.toString.
pub fn java_float_to_string(value: f32) -> String {
    super::res::java_float_to_string(value)
}

/// Java Double.toString.
pub fn java_double_to_string(value: f64) -> String {
    super::res::java_double_to_string(value)
}
