// Value model ported from brut.androlib.res.table.value.*.
use crate::res::encoder::{
    encode_attribute_value_typed, encode_text_value, encode_attribute_value, normalize_format_specifiers, ATTR_TYPE_ANY,
};
use crate::res::serializer::ResXmlSerializer;
use crate::res::stringpool::Text;
use crate::res::table::{entry_of, pkg_of, type_of, ResTable};

// ResValue type constants.
pub const TYPE_NULL: u8 = 0x00;
pub const TYPE_REFERENCE: u8 = 0x01;
pub const TYPE_ATTRIBUTE: u8 = 0x02;
pub const TYPE_STRING: u8 = 0x03;
pub const TYPE_FLOAT: u8 = 0x04;
pub const TYPE_DIMENSION: u8 = 0x05;
pub const TYPE_FRACTION: u8 = 0x06;
pub const TYPE_DYNAMIC_REFERENCE: u8 = 0x07;
pub const TYPE_DYNAMIC_ATTRIBUTE: u8 = 0x08;
pub const TYPE_FIRST_INT: u8 = 0x10;
pub const TYPE_INT_DEC: u8 = 0x10;
pub const TYPE_INT_HEX: u8 = 0x11;
pub const TYPE_INT_BOOLEAN: u8 = 0x12;
pub const TYPE_FIRST_COLOR_INT: u8 = 0x1C;
pub const TYPE_INT_COLOR_ARGB8: u8 = 0x1C;
pub const TYPE_INT_COLOR_RGB8: u8 = 0x1D;
pub const TYPE_INT_COLOR_ARGB4: u8 = 0x1E;
pub const TYPE_INT_COLOR_RGB4: u8 = 0x1F;
pub const TYPE_LAST_COLOR_INT: u8 = 0x1F;
pub const TYPE_LAST_INT: u8 = 0x1F;

pub const DATA_NULL_UNDEFINED: i32 = 0;
pub const DATA_NULL_EMPTY: i32 = 1;

// Attr bag keys.
pub const ATTR_TYPE_KEY: u32 = 0x01000000;
pub const ATTR_MIN_KEY: u32 = 0x01000001;
pub const ATTR_MAX_KEY: u32 = 0x01000002;
pub const ATTR_L10N_KEY: u32 = 0x01000003;

// Plurals bag keys.
pub const ATTR_OTHER: u32 = 0x01000004;
pub const ATTR_ZERO: u32 = 0x01000005;
pub const ATTR_ONE: u32 = 0x01000006;
pub const ATTR_TWO: u32 = 0x01000007;
pub const ATTR_FEW: u32 = 0x01000008;
pub const ATTR_MANY: u32 = 0x01000009;

pub const ATTR_TYPE_REFERENCE: u32 = 1 << 0;
pub const ATTR_TYPE_STRING: u32 = 1 << 1;
pub const ATTR_TYPE_INTEGER: u32 = 1 << 2;
pub const ATTR_TYPE_BOOLEAN: u32 = 1 << 3;
pub const ATTR_TYPE_COLOR: u32 = 1 << 4;
pub const ATTR_TYPE_FLOAT: u32 = 1 << 5;
pub const ATTR_TYPE_DIMENSION: u32 = 1 << 6;
pub const ATTR_TYPE_FRACTION: u32 = 1 << 7;
pub const ATTR_TYPE_ENUM: u32 = 1 << 16;
pub const ATTR_TYPE_FLAGS: u32 = 1 << 17;

#[derive(Debug, Clone)]
pub enum ResValue {
    Primitive { vtype: u8, data: i32 },
    Str { text: Text },
    Ref { group_id: u8, res_id: u32, as_attr: bool },
    FileRef { path: String },
    CustomId,
    Bag(BagValue),
}

#[derive(Debug, Clone)]
pub enum BagValue {
    Attr(AttrData),
    Style(StyleData),
    Array(Vec<ResValue>),
    Plurals(Vec<(u32, ResValue)>),
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub group_id: u8,
    pub key_id: u32,
    pub value: i32, // ResPrimitive data
    pub value_type: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttrKind {
    Plain,
    Enum,
    Flags,
}

#[derive(Debug, Clone)]
pub struct AttrData {
    pub parent_group: u8,
    pub parent_id: u32,
    pub attr_type: u32,
    pub min: i32,
    pub max: i32,
    pub l10n: u32,
    pub symbols: Vec<Symbol>,
    pub kind: AttrKind,
}

impl AttrData {
    pub fn default_attr() -> AttrData {
        AttrData {
            parent_group: 0,
            parent_id: 0,
            attr_type: ATTR_TYPE_ANY,
            min: i32::MIN,
            max: i32::MAX,
            l10n: 0,
            symbols: Vec::new(),
            kind: AttrKind::Plain,
        }
    }

    pub fn parse(parent_group: u8, parent_id: u32, raw_items: &[(u32, ResValue)]) -> AttrData {
        let mut attr_type = ATTR_TYPE_ANY;
        let mut min = i32::MIN;
        let mut max = i32::MAX;
        let mut l10n = 0;

        let mut i = 0;
        let n = raw_items.len();
        while i < n {
            let (key, value) = &raw_items[i];
            let data = match value {
                ResValue::Primitive { data, .. } => *data,
                _ => 0,
            };
            match *key {
                ATTR_TYPE_KEY => attr_type = data as u32,
                ATTR_MIN_KEY => min = data,
                ATTR_MAX_KEY => max = data,
                ATTR_L10N_KEY => l10n = data as u32,
                _ => break,
            }
            i += 1;
        }

        let mut symbols = Vec::new();
        for (key, value) in &raw_items[i..] {
            let data = match value {
                ResValue::Primitive { data, .. } => *data,
                _ => 0,
            };
            symbols.push(Symbol {
                group_id: parent_group,
                key_id: *key,
                value: data,
                value_type: match value {
                    ResValue::Primitive { vtype, .. } => *vtype,
                    _ => TYPE_INT_DEC,
                },
            });
        }

        let kind = if (attr_type & ATTR_TYPE_ENUM) != 0 {
            AttrKind::Enum
        } else if (attr_type & ATTR_TYPE_FLAGS) != 0 {
            AttrKind::Flags
        } else {
            AttrKind::Plain
        };

        AttrData {
            parent_group,
            parent_id,
            attr_type,
            min,
            max,
            l10n,
            symbols,
            kind,
        }
    }

    /// ResAttribute.addValueType
    pub fn add_value_type(&mut self, value_type: u8) {
        if (self.attr_type & ATTR_TYPE_ANY) == ATTR_TYPE_ANY {
            return;
        }
        match value_type {
            TYPE_NULL | TYPE_REFERENCE | TYPE_DYNAMIC_REFERENCE | TYPE_ATTRIBUTE | TYPE_DYNAMIC_ATTRIBUTE => {
                self.attr_type |= ATTR_TYPE_REFERENCE;
            }
            TYPE_STRING => self.attr_type |= ATTR_TYPE_STRING,
            TYPE_FLOAT => self.attr_type |= ATTR_TYPE_FLOAT,
            TYPE_DIMENSION => self.attr_type |= ATTR_TYPE_DIMENSION,
            TYPE_FRACTION => self.attr_type |= ATTR_TYPE_FRACTION,
            TYPE_INT_BOOLEAN => self.attr_type |= ATTR_TYPE_BOOLEAN,
            t if (TYPE_FIRST_COLOR_INT..=TYPE_LAST_COLOR_INT).contains(&t) => self.attr_type |= ATTR_TYPE_COLOR,
            t if (TYPE_FIRST_INT..=TYPE_LAST_INT).contains(&t) => self.attr_type |= ATTR_TYPE_INTEGER,
            _ => {}
        }
    }

    /// ResAttribute.renderFormat
    pub fn render_format(&self) -> Option<String> {
        if (self.attr_type & ATTR_TYPE_ANY) == ATTR_TYPE_ANY {
            return None;
        }
        const MASKS: [u32; 8] = [
            ATTR_TYPE_STRING,
            ATTR_TYPE_INTEGER,
            ATTR_TYPE_BOOLEAN,
            ATTR_TYPE_COLOR,
            ATTR_TYPE_FLOAT,
            ATTR_TYPE_DIMENSION,
            ATTR_TYPE_FRACTION,
            ATTR_TYPE_REFERENCE,
        ];
        const NAMES: [&str; 8] = ["string", "integer", "boolean", "color", "float", "dimension", "fraction", "reference"];
        let mut sb = String::new();
        for i in 0..MASKS.len() {
            if (self.attr_type & MASKS[i]) != 0 {
                if !sb.is_empty() {
                    sb.push('|');
                }
                sb.push_str(NAMES[i]);
            }
        }
        if sb.is_empty() {
            None
        } else {
            Some(sb)
        }
    }
}

#[derive(Debug, Clone)]
pub struct StyleData {
    pub parent_group: u8,
    pub parent_id: u32,
    /// (group context, attr res id, value)
    pub items: Vec<(u8, u32, ResValue)>,
}

// ---------------------------------------------------------------------------
// Format queries
// ---------------------------------------------------------------------------

pub fn value_format(v: &ResValue) -> Option<&'static str> {
    match v {
        ResValue::Primitive { vtype, .. } => match *vtype {
            TYPE_NULL | TYPE_REFERENCE | TYPE_DYNAMIC_REFERENCE | TYPE_ATTRIBUTE | TYPE_DYNAMIC_ATTRIBUTE => {
                Some("reference")
            }
            TYPE_STRING => Some("string"),
            TYPE_FLOAT => Some("float"),
            TYPE_DIMENSION => Some("dimension"),
            TYPE_FRACTION => Some("fraction"),
            TYPE_INT_BOOLEAN => Some("boolean"),
            t if (TYPE_FIRST_COLOR_INT..=TYPE_LAST_COLOR_INT).contains(&t) => Some("color"),
            t if (TYPE_FIRST_INT..=TYPE_LAST_INT).contains(&t) => Some("integer"),
            _ => None,
        },
        ResValue::Str { .. } => Some("string"),
        ResValue::Ref { .. } => Some("reference"),
        _ => None,
    }
}

fn is_bag_type(type_name: &str) -> bool {
    matches!(type_name, "array" | "attr" | "^attr-private" | "plurals" | "style")
}

/// ResTypeSpec.isValueCompatible
pub fn is_value_compatible(type_name: &str, v: &ResValue) -> bool {
    if is_bag_type(type_name) {
        return false;
    }
    let format = match value_format(v) {
        Some(f) => f,
        None => return false,
    };
    if format == "reference" {
        return true;
    }
    let type_formats: &[&str] = match type_name {
        "bool" => &["boolean"],
        "color" => &["color"],
        "dimen" => &["float", "fraction", "dimension"],
        "drawable" => &["color"],
        "fraction" => &["float", "fraction", "dimension"],
        "integer" => &["integer"],
        "string" => &["string"],
        _ => return false,
    };
    type_formats.contains(&format)
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// Java Float.toString-compatible rendering.
pub fn java_float_to_string(value: f32) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // Shortest round-trip digits via Rust's scientific formatter.
    let sci = format!("{:e}", value); // e.g. "1.234e5", "-1e-4"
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
        // Plain decimal notation.
        let nd = digits.len() as i32;
        let point = 1 + exp; // digits before the decimal point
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
        // Scientific notation like Java: d.dddE±x (no plus sign).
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

fn float_to_string(value: f32) -> String {
    if value == value.trunc() && value.abs() < 9.2e18 {
        format!("{:.1}", value)
    } else {
        java_float_to_string(value)
    }
}

/// ResPrimitive.complexToFloat
fn complex_to_float(complex: u32) -> f32 {
    const MANTISSA_MULT: f32 = 1.0 / 256.0;
    const RADIX_MULTS: [f32; 4] = [
        MANTISSA_MULT,
        1.0 / 128.0 * MANTISSA_MULT,
        1.0 / 32768.0 * MANTISSA_MULT,
        1.0 / 8388608.0 * MANTISSA_MULT,
    ];
    let mantissa = (complex & 0xFFFFFF00) as i32;
    mantissa as f32 * RADIX_MULTS[((complex >> 4) & 0x3) as usize]
}

impl ResValue {
    /// ResItem.parse
    pub fn parse_item(group_id: u8, vtype: u8, data: i32) -> ResValue {
        match vtype {
            TYPE_NULL => {
                if data == DATA_NULL_EMPTY {
                    ResValue::Primitive { vtype: TYPE_NULL, data: DATA_NULL_EMPTY }
                } else {
                    ResValue::Primitive { vtype: TYPE_NULL, data: DATA_NULL_UNDEFINED }
                }
            }
            TYPE_REFERENCE | TYPE_DYNAMIC_REFERENCE => ResValue::Ref { group_id, res_id: data as u32, as_attr: false },
            TYPE_ATTRIBUTE | TYPE_DYNAMIC_ATTRIBUTE => ResValue::Ref { group_id, res_id: data as u32, as_attr: true },
            TYPE_FLOAT | TYPE_DIMENSION | TYPE_FRACTION => ResValue::Primitive { vtype, data },
            t if (TYPE_FIRST_INT..=TYPE_LAST_INT).contains(&t) => ResValue::Primitive { vtype, data },
            _ => ResValue::Primitive { vtype: TYPE_NULL, data: DATA_NULL_UNDEFINED },
        }
    }

    pub fn is_primitive(&self) -> bool {
        matches!(self, ResValue::Primitive { .. })
    }

    pub fn primitive_data(&self) -> Option<i32> {
        match self {
            ResValue::Primitive { data, .. } => Some(*data),
            _ => None,
        }
    }

    pub fn primitive_type(&self) -> Option<u8> {
        match self {
            ResValue::Primitive { vtype, .. } => Some(*vtype),
            _ => None,
        }
    }

    /// ResReference.resolve: fixed-up id + spec lookup.
    pub fn resolve_ref_id(&self, group_id: u8, res_id: u32) -> u32 {
        if pkg_of(res_id) == 0 && group_id != 0 {
            return ((group_id as u32) << 24) | (res_id & 0x00FFFFFF);
        }
        res_id
    }

    /// ResReference.toXmlTextValue
    pub fn ref_to_text(t: &ResTable, group_id: u8, res_id: u32, as_attr: bool) -> String {
        let fixed = if pkg_of(res_id) == 0 && group_id != 0 {
            ((group_id as u32) << 24) | (res_id & 0x00FFFFFF)
        } else {
            res_id
        };
        let spec = t.resolve_spec(fixed);
        match spec {
            None => "@null".to_string(),
            Some(spec) => {
                let spec_group = pkg_of(spec.res_id);
                let include_package = group_id != spec_group;
                let type_name = t
                    .resolve_spec_type_name(spec.res_id)
                    .unwrap_or_else(|| "attr".to_string());
                let include_type = !as_attr || type_name != "attr";
                let pkg_name = t.package_group_name(spec_group);
                format!(
                    "{}{}{}{}",
                    if as_attr { "?" } else { "@" },
                    if include_package {
                        format!("{}:", pkg_name.unwrap_or_default())
                    } else {
                        String::new()
                    },
                    if include_type { format!("{}/", type_name) } else { String::new() },
                    spec.name
                )
            }
        }
    }

    /// ResPrimitive.toXmlTextValue / ResString / ResReference dispatch.
    pub fn to_xml_text_value(&self, t: &ResTable) -> String {
        match self {
            ResValue::Primitive { vtype, data } => primitive_to_text(*vtype, *data),
            ResValue::Str { text } => encode_text_value(text),
            ResValue::Ref { group_id, res_id, as_attr } => ResValue::ref_to_text(t, *group_id, *res_id, *as_attr),
            ResValue::CustomId => String::new(),
            ResValue::FileRef { path } => path.clone(),
            ResValue::Bag(_) => String::new(),
        }
    }

    pub fn to_xml_attr_value(&self, t: &ResTable) -> String {
        match self {
            ResValue::Str { text } => encode_attribute_value(text),
            _ => self.to_xml_text_value(t),
        }
    }
}

pub fn primitive_to_text(vtype: u8, data: i32) -> String {
    match vtype {
        TYPE_NULL => {
            if data == DATA_NULL_EMPTY {
                "@empty".to_string()
            } else {
                "@null".to_string()
            }
        }
        TYPE_FLOAT => float_to_string(f32::from_bits(data as u32)),
        TYPE_DIMENSION => {
            let mut value = float_to_string(complex_to_float(data as u32));
            let unit_type = (data as u32) & 0xF;
            match unit_type {
                0 => value.push_str("px"),
                1 => value.push_str("dp"),
                2 => value.push_str("sp"),
                3 => value.push_str("pt"),
                4 => value.push_str("in"),
                5 => value.push_str("mm"),
                _ => value.push_str("??"),
            }
            value
        }
        TYPE_FRACTION => {
            let mut value = float_to_string(complex_to_float(data as u32) * 100.0);
            let unit_type = (data as u32) & 0xF;
            match unit_type {
                0 => value.push('%'),
                1 => value.push_str("%p"),
                _ => value.push_str("??"),
            }
            value
        }
        TYPE_INT_BOOLEAN => {
            if data != 0 {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        t if (TYPE_FIRST_COLOR_INT..=TYPE_LAST_COLOR_INT).contains(&t) => match t {
            TYPE_INT_COLOR_RGB8 => format!("#{:06x}", (data as u32) & 0xFFFFFF),
            TYPE_INT_COLOR_ARGB4 => format!(
                "#{:x}{:x}{:x}{:x}",
                ((data as u32) >> 28) & 0xF,
                ((data as u32) >> 20) & 0xF,
                ((data as u32) >> 12) & 0xF,
                ((data as u32) >> 4) & 0xF
            ),
            TYPE_INT_COLOR_RGB4 => format!(
                "#{:x}{:x}{:x}",
                ((data as u32) >> 20) & 0xF,
                ((data as u32) >> 12) & 0xF,
                ((data as u32) >> 4) & 0xF
            ),
            _ => format!("#{:08x}", data as u32),
        },
        t if (TYPE_FIRST_INT..=TYPE_LAST_INT).contains(&t) => match t {
            TYPE_INT_HEX => format!("0x{:x}", data),
            _ => data.to_string(),
        },
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Attribute value formatting (ResAttribute.formatValue)
// ---------------------------------------------------------------------------

/// ResEnum/ResFlags formatValueFromSymbols + ResAttribute.formatValue.
pub fn attr_format_value(attr: &AttrData, t: &ResTable, value: &ResValue, as_attr: bool) -> String {
    // formatValueFromSymbols
    let formatted = match attr.kind {
        AttrKind::Enum => format_from_enum_symbols(attr, t, value),
        AttrKind::Flags => format_from_flag_symbols(attr, t, value),
        AttrKind::Plain => None,
    };
    if let Some(f) = formatted {
        return f;
    }

    if as_attr {
        if let ResValue::Str { text } = value {
            return encode_attribute_value_typed(text, attr.attr_type);
        }
    }

    if as_attr {
        value.to_xml_attr_value(t)
    } else {
        value.to_xml_text_value(t)
    }
}

fn is_symbol_value_type(value: &ResValue) -> Option<i32> {
    if let Some(vtype) = value.primitive_type() {
        if vtype == TYPE_INT_DEC || vtype == TYPE_INT_HEX {
            return value.primitive_data();
        }
    }
    None
}

fn format_from_enum_symbols(attr: &AttrData, t: &ResTable, value: &ResValue) -> Option<String> {
    let data = is_symbol_value_type(value)?;
    let mut formatted: Option<String> = None;
    for symbol in &attr.symbols {
        if symbol.value != data {
            continue;
        }
        let fixed = t_resolve_fix(t, symbol.group_id, symbol.key_id);
        let spec = t.resolve_spec(fixed);
        match spec {
            None => continue,
            Some(spec) => {
                formatted = Some(spec.name.clone());
                if data == -1 && spec.name == "fill_parent" {
                    continue;
                }
                break;
            }
        }
    }
    formatted
}

fn format_from_flag_symbols(attr: &AttrData, t: &ResTable, value: &ResValue) -> Option<String> {
    let data = is_symbol_value_type(value)?;
    // Sorted symbols: by bit count desc, then raw value asc.
    let mut sorted: Vec<&Symbol> = attr.symbols.iter().collect();
    sorted.sort_by(|a, b| {
        let bc_a = (a.value as u32).count_ones();
        let bc_b = (b.value as u32).count_ones();
        bc_b.cmp(&bc_a).then(a.value.cmp(&b.value))
    });

    let mut symbols: Vec<&Symbol> = Vec::new();
    if data == 0 {
        for symbol in &sorted {
            if symbol.value == 0 {
                symbols.push(symbol);
            }
        }
    } else {
        let mut mask: i32 = 0;
        for symbol in &sorted {
            let flag = symbol.value;
            if (data & flag) != flag || (mask & flag) == flag {
                continue;
            }
            symbols.push(symbol);
            mask |= flag;
            if mask == data {
                break;
            }
        }
        if mask != data {
            return None;
        }
        // Filter out redundant flags.
        if symbols.len() > 2 {
            let mut filtered: Vec<&Symbol> = Vec::new();
            for i in 0..symbols.len() {
                let mut m = 0;
                for j in 0..symbols.len() {
                    if j != i {
                        m |= symbols[j].value;
                    }
                }
                if (symbols[i].value & !m) == 0 {
                    continue;
                }
                filtered.push(symbols[i]);
            }
            symbols = filtered;
        }
    }

    let mut sb = String::new();
    for symbol in symbols.iter() {
        let fixed = t_resolve_fix(t, symbol.group_id, symbol.key_id);
        let spec = t.resolve_spec(fixed);
        if let Some(spec) = spec {
            if !sb.is_empty() {
                sb.push('|');
            }
            sb.push_str(&spec.name);
        }
    }
    if symbols.is_empty() {
        None
    } else {
        Some(sb)
    }
}

fn t_resolve_fix(_t: &ResTable, group_id: u8, res_id: u32) -> u32 {
    if pkg_of(res_id) == 0 && group_id != 0 {
        ((group_id as u32) << 24) | (res_id & 0x00FFFFFF)
    } else {
        res_id
    }
}

// ---------------------------------------------------------------------------
// Values XML serialization
// ---------------------------------------------------------------------------

pub struct EntryCtx {
    pub type_name: String, // type spec name
    pub entry_name: String,
    pub res_id: u32,
}

impl ResValue {
    /// serializeToValuesXml for item values (ResPrimitive, ResString, ResReference, ResCustom).
    pub fn serialize_to_values_xml(&self, serial: &mut ResXmlSerializer, t: &ResTable, ctx: &EntryCtx) {
        match self {
            ResValue::CustomId => {
                // ResCustom.ID: always an <id> tag, no compatibility check.
                serial.start_tag(None, "id");
                serial.attribute(None, "name", &ctx.entry_name);
                serial.end_tag(None, "id");
            }
            ResValue::Bag(_) => {}
            _ => {
                let as_item = !is_value_compatible(&ctx.type_name, self);
                let tag = if as_item { "item" } else { &ctx.type_name };
                serial.start_tag(None, tag);
                if as_item {
                    serial.attribute(None, "type", &ctx.type_name);
                }
                serial.attribute(None, "name", &ctx.entry_name);
                if as_item {
                    if let Some(f) = value_format(self) {
                        serial.attribute(None, "format", f);
                    }
                }
                match self {
                    ResValue::Str { text } => {
                        let raw = !as_item && !is_formatted(text);
                        if raw {
                            serial.attribute(None, "formatted", "false");
                        }
                        let body = self.to_xml_text_value(t);
                        if !body.is_empty() {
                            serial.text(&body);
                        }
                    }
                    ResValue::Ref { group_id, res_id, .. } => {
                        let fixed = t_resolve_fix(t, *group_id, *res_id);
                        let needs_body = t.resolve_spec(fixed).is_some() || ctx.type_name == "string";
                        if needs_body {
                            serial.text(&self.to_xml_text_value(t));
                        }
                    }
                    _ => {
                        serial.text(&self.to_xml_text_value(t));
                    }
                }
                serial.end_tag(None, tag);
            }
        }
    }
}

fn is_formatted(text: &Text) -> bool {
    let s = text.value();
    if s.is_empty() {
        return true;
    }
    let (sequential, positional) = crate::res::encoder::find_format_specifiers(s);
    sequential.is_empty() || sequential.len() + positional.len() <= 1
}

impl BagValue {
    pub fn parse(type_name: &str, group_id: u8, parent_id: u32, raw_items: &[(u32, ResValue)]) -> Option<BagValue> {
        match type_name {
            "array" => Some(BagValue::Array(raw_items.iter().map(|(_, v)| v.clone()).collect())),
            "attr" | "^attr-private" => {
                Some(BagValue::Attr(AttrData::parse(group_id, parent_id, raw_items)))
            }
            "plurals" => Some(BagValue::Plurals(raw_items.to_vec())),
            "style" => Some(BagValue::Style(StyleData {
                parent_group: group_id,
                parent_id,
                items: raw_items.iter().map(|(k, v)| (group_id, *k, v.clone())).collect(),
            })),
            _ => None,
        }
    }
}

impl BagValue {
    pub fn serialize_to_values_xml(&self, serial: &mut ResXmlSerializer, t: &ResTable, ctx: &EntryCtx) {
        match self {
            BagValue::Attr(attr) => serialize_attr(serial, t, ctx, attr),
            BagValue::Style(style) => serialize_style(serial, t, ctx, style),
            BagValue::Array(items) => serialize_array(serial, t, ctx, items),
            BagValue::Plurals(items) => serialize_plurals(serial, t, ctx, items),
        }
    }
}

fn serialize_attr(serial: &mut ResXmlSerializer, t: &ResTable, ctx: &EntryCtx, attr: &AttrData) {
    let _ = t;
    serial.start_tag(None, "attr");
    serial.attribute(None, "name", &ctx.entry_name);
    if let Some(format) = attr.render_format() {
        serial.attribute(None, "format", &format);
    }
    if attr.min != i32::MIN {
        serial.attribute(None, "min", &attr.min.to_string());
    }
    if attr.max != i32::MAX {
        serial.attribute(None, "max", &attr.max.to_string());
    }
    if attr.l10n == 1 {
        serial.attribute(None, "localization", "suggested");
    }
    // serializeSymbolsToValuesXml
    for symbol in &attr.symbols {
        let fixed = t_resolve_fix(t, symbol.group_id, symbol.key_id);
        let spec = t.resolve_spec(fixed);
        match spec {
            None => continue,
            Some(spec) => {
                let tag = match attr.kind {
                    AttrKind::Enum => "enum",
                    AttrKind::Flags => "flag",
                    AttrKind::Plain => "enum",
                };
                serial.start_tag(None, tag);
                serial.attribute(None, "name", &spec.name);
                serial.attribute(None, "value", &primitive_to_text(symbol.value_type, symbol.value));
                serial.end_tag(None, tag);
            }
        }
    }
    serial.end_tag(None, "attr");
}

fn serialize_style(serial: &mut ResXmlSerializer, t: &ResTable, ctx: &EntryCtx, style: &StyleData) {
    serial.start_tag(None, "style");
    serial.attribute(None, "name", &ctx.entry_name);
    let parent_fixed = t_resolve_fix(t, style.parent_group, style.parent_id);
    if t.resolve_spec(parent_fixed).is_some() {
        serial.attribute(None, "parent", &ResValue::ref_to_text(t, style.parent_group, style.parent_id, false));
    } else if ctx.entry_name.contains('.') {
        serial.attribute(None, "parent", "");
    }

    let mut processed_keys = std::collections::HashSet::new();
    for (group_id, key_id, value) in &style.items {
        let fixed = t_resolve_fix(t, *group_id, *key_id);
        let entry = t.resolve_entry(fixed);
        let key_entry = match entry {
            Some(e) => e,
            None => continue,
        };
        if processed_keys.contains(&fixed) {
            continue;
        }
        processed_keys.insert(fixed);

        let include_package = *group_id != pkg_of(key_entry.res_id);
        let key_name = if include_package {
            format!("{}:{}", t.package_group_name(pkg_of(key_entry.res_id)).unwrap_or_default(), key_entry_name(t, key_entry))
        } else {
            key_entry_name(t, key_entry)
        };

        // Format the value with the attribute entry's value.
        let body = match attr_meta_of_entry(t, key_entry) {
            Some(attr) => attr_format_value(&attr, t, value, false),
            None => {
                let default_attr = AttrData::default_attr();
                attr_format_value(&default_attr, t, value, false)
            }
        };

        serial.start_tag(None, "item");
        serial.attribute(None, "name", &key_name);
        serial.text(&body);
        serial.end_tag(None, "item");
    }
    serial.end_tag(None, "style");
}

fn key_entry_name(t: &ResTable, entry: &crate::res::table::ResEntry) -> String {
    match t.resolve_spec(entry.res_id) {
        Some(spec) => spec.name.clone(),
        None => String::new(),
    }
}

fn attr_meta_of_entry(t: &ResTable, entry: &crate::res::table::ResEntry) -> Option<AttrData> {
    match &entry.value {
        ResValue::Bag(BagValue::Attr(a)) => Some(a.clone()),
        _ => None,
    }
}

fn serialize_array(serial: &mut ResXmlSerializer, t: &ResTable, ctx: &EntryCtx, items: &[ResValue]) {
    // resolveFormat
    let mut format: Option<String> = None;
    for value in items {
        if let ResValue::Primitive { vtype: TYPE_NULL, .. } = value {
            continue;
        }
        let item_format = match value {
            ResValue::Ref { group_id, res_id, .. } => {
                let fixed = t_resolve_fix(t, *group_id, *res_id);
                t.resolve_spec(fixed).map(|spec| spec_type_name(t, spec.res_id))
            }
            _ => value_format(value).map(|s| s.to_string()),
        };
        match item_format {
            None => continue,
            Some(f) => {
                if format.is_none() {
                    format = Some(f);
                } else if format.as_deref() != Some(f.as_str()) {
                    format = None;
                    break;
                }
            }
        }
    }

    let mut tag_name = "array";
    if let Some(f) = &format {
        if f == "string" || f == "integer" {
            tag_name = if f == "string" { "string-array" } else { "integer-array" };
        }
    }

    serial.start_tag(None, tag_name);
    serial.attribute(None, "name", &ctx.entry_name);
    for value in items {
        serial.start_tag(None, "item");
        let body = value.to_xml_text_value(t);
        serial.text(&body);
        serial.end_tag(None, "item");
    }
    serial.end_tag(None, tag_name);
}

fn spec_type_name(t: &ResTable, res_id: u32) -> String {
    t.resolve_spec_type_name(res_id).unwrap_or_else(|| "attr".into())
}

fn serialize_plurals(serial: &mut ResXmlSerializer, t: &ResTable, ctx: &EntryCtx, items: &[(u32, ResValue)]) {
    serial.start_tag(None, "plurals");
    serial.attribute(None, "name", &ctx.entry_name);
    for (key, value) in items {
        let quantity = match *key {
            ATTR_OTHER => "other",
            ATTR_ZERO => "zero",
            ATTR_ONE => "one",
            ATTR_TWO => "two",
            ATTR_FEW => "few",
            ATTR_MANY => "many",
            _ => continue,
        };
        let mut body = value.to_xml_text_value(t);
        if !body.is_empty() {
            body = normalize_format_specifiers(&body);
        }
        serial.start_tag(None, "item");
        serial.attribute(None, "quantity", quantity);
        serial.text(&body);
        serial.end_tag(None, "item");
    }
    serial.end_tag(None, "plurals");
}

impl ResTable {
    pub fn package_group_name(&self, group_id: u8) -> Option<String> {
        self.get_package_group_index(group_id).map(|i| self.package_groups[i].name.clone())
    }

    pub fn resolve_spec_type_name(&self, res_id: u32) -> Option<String> {
        let g = self.get_package_group_index(pkg_of(res_id))?;
        let group = &self.package_groups[g];
        // Find the spec, then its type spec name.
        for pkg in &group.packages {
            let resolved = pkg.resolve_alias_local(res_id);
            if let Some(spec) = pkg.entry_specs.get(&resolved) {
                if let Some(ts) = pkg.type_specs.get(&type_of(resolved)) {
                    return Some(ts.name.clone());
                }
            }
        }
        None
    }
}

impl crate::res::table::ResPackage {
    pub fn resolve_alias_local(&self, res_id: u32) -> u32 {
        *self.aliases.get(&res_id).unwrap_or(&res_id)
    }
}

// Silence unused warnings for re-exported helpers.
#[allow(unused)]
fn entry_of_helper(id: u32) -> u32 {
    entry_of(id)
}
