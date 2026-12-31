// A minimal non-namespace-aware XML DOM used to mirror apktool's
// XmlUtils.loadDocument / saveDocument round-trip (used to strip
// versionCode/versionName from the decoded manifest).

#[derive(Debug, Clone)]
pub enum Node {
    Element {
        name: String,
        attrs: Vec<(String, String)>,
        children: Vec<Node>,
    },
    Text(String),
}

pub struct Document {
    pub root: Node,
}

/// Parses a text XML document (prolog + one root element).
pub fn parse(xml: &str) -> Result<Document, String> {
    let mut pos = 0usize;
    let bytes = xml.as_bytes();
    // Skip prolog.
    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            if xml[pos..].starts_with("<?xml") {
                // Skip to '?>'.
                match xml[pos..].find("?>") {
                    Some(end) => {
                        pos += end + 2;
                        continue;
                    }
                    None => return Err("Bad prolog".into()),
                }
            }
            break;
        }
        pos += 1;
    }
    let (node, next) = parse_element(xml, pos)?;
    // Ignore trailing content (whitespace).
    let _ = next;
    Ok(Document { root: node })
}

fn parse_element(xml: &str, mut pos: usize) -> Result<(Node, usize), String> {
    if !xml[pos..].starts_with('<') {
        return Err("Expected element".into());
    }
    pos += 1;
    let name_start = pos;
    while pos < xml.len() && xml.as_bytes()[pos] != b' ' && xml.as_bytes()[pos] != b'>' && xml.as_bytes()[pos] != b'/' {
        pos += 1;
    }
    let name = xml[name_start..pos].to_string();
    let mut attrs: Vec<(String, String)> = Vec::new();
    let mut children: Vec<Node> = Vec::new();
    let mut self_closing = false;

    // Parse attributes.
    loop {
        // Skip whitespace.
        while pos < xml.len() && xml.as_bytes()[pos] == b' ' {
            pos += 1;
        }
        if pos >= xml.len() {
            return Err("Unexpected EOF in tag".into());
        }
        let b = xml.as_bytes()[pos];
        if b == b'>' {
            pos += 1;
            break;
        }
        if b == b'/' {
            // Self-closing.
            if xml[pos..].starts_with("/>") {
                pos += 2;
                self_closing = true;
                break;
            }
            return Err("Bad tag".into());
        }
        // Attribute name.
        let ns = pos;
        while pos < xml.len() && xml.as_bytes()[pos] != b'=' {
            pos += 1;
        }
        if pos >= xml.len() {
            return Err("Expected '='".into());
        }
        let attr_name = xml[ns..pos].trim().to_string();
        pos += 1; // '='
        while pos < xml.len() && xml.as_bytes()[pos] == b' ' {
            pos += 1;
        }
        if pos >= xml.len() || xml.as_bytes()[pos] != b'"' {
            return Err("Expected quoted attr value".into());
        }
        pos += 1;
        let vs = pos;
        while pos < xml.len() && xml.as_bytes()[pos] != b'"' {
            pos += 1;
        }
        if pos >= xml.len() {
            return Err("Unterminated attr value".into());
        }
        let raw_value = &xml[vs..pos];
        pos += 1;
        attrs.push((attr_name, unescape(raw_value)));
    }

    if self_closing {
        return Ok((Node::Element { name, attrs, children }, pos));
    }

    // Parse children until matching end tag.
    loop {
        // Find next '<'.
        let text_start = pos;
        while pos < xml.len() && xml.as_bytes()[pos] != b'<' {
            pos += 1;
        }
        if pos > text_start {
            children.push(Node::Text(xml[text_start..pos].to_string()));
        }
        if pos >= xml.len() {
            return Err("Unexpected EOF (no end tag)".into());
        }
        if xml[pos..].starts_with("</") {
            // End tag.
            let end = match xml[pos..].find('>') {
                Some(e) => pos + e,
                None => return Err("Bad end tag".into()),
            };
            pos = end + 1;
            break;
        }
        let (child, next) = parse_element(xml, pos)?;
        children.push(child);
        pos = next;
    }

    Ok((Node::Element { name, attrs, children }, pos))
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(idx) = rest.find('&') {
        out.push_str(&rest[..idx]);
        let after = &rest[idx..];
        if let Some(end) = after.find(';') {
            let entity = &after[1..end];
            let ch = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => {
                    if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                    } else if let Some(dec) = entity.strip_prefix('#') {
                        dec.parse::<u32>().ok().and_then(char::from_u32)
                    } else {
                        None
                    }
                }
            };
            match ch {
                Some(c) => out.push(c),
                None => out.push_str(after[..end + 1].to_string().as_str()),
            }
            rest = &after[end + 1..];
        } else {
            out.push_str(after);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// JDK identity-transformer style serialization (matching XmlUtils.saveDocument output).
pub fn serialize(doc: &Document) -> String {
    let mut out = String::new();
    serialize_node(&mut out, &doc.root);
    out
}

fn serialize_node(out: &mut String, node: &Node) {
    match node {
        Node::Text(t) => {
            out.push_str(&escape_text(t));
        }
        Node::Element { name, attrs, children } => {
            out.push('<');
            out.push_str(name);
            // The JDK identity transformer emits namespace declarations first,
            // then the remaining attributes sorted by name.
            let mut sorted: Vec<&(String, String)> = attrs.iter().collect();
            sorted.sort_by(|a, b| cmp_utf16(&a.0, &b.0));
            sorted.sort_by_key(|a| !a.0.starts_with("xmlns"));
            for (a_name, a_value) in sorted {
                out.push(' ');
                out.push_str(a_name);
                out.push_str("=\"");
                out.push_str(&escape_attr(a_value));
                out.push('"');
            }
            if children.is_empty() {
                out.push_str("/>");
            } else {
                out.push('>');
                for child in children {
                    serialize_node(out, child);
                }
                out.push_str("</");
                out.push_str(name);
                out.push('>');
            }
        }
    }
}

fn escape_text(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_attr(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            _ => out.push(ch),
        }
    }
    out
}

fn cmp_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    let ua: Vec<u16> = a.encode_utf16().collect();
    let ub: Vec<u16> = b.encode_utf16().collect();
    ua.cmp(&ub)
}

impl Document {
    /// Finds elements by tag name (recursive, document order).
    pub fn find_elements<'a>(&'a self, name: &str) -> Vec<&'a Node> {
        let mut out = Vec::new();
        find_elements_node(&self.root, name, &mut out);
        out
    }
}

fn find_elements_node<'a>(node: &'a Node, name: &str, out: &mut Vec<&'a Node>) {
    if let Node::Element { name: n, children, .. } = node {
        if n == name {
            out.push(node);
        }
        for c in children {
            find_elements_node(c, name, out);
        }
    }
}

/// Removes an attribute from the root element (used for versionCode/versionName).
pub fn remove_root_attr(doc: &mut Document, name: &str) -> bool {
    if let Node::Element { attrs, .. } = &mut doc.root {
        let before = attrs.len();
        attrs.retain(|(n, _)| n != name);
        return attrs.len() != before;
    }
    false
}

/// XPath-ish: /resources/<tag>[@name='<key>' text.
pub fn pull_value(xml: &str, tag: &str, key: &str) -> Option<String> {
    let doc = parse(xml).ok()?;
    let elements = doc.find_elements(tag);
    for el in elements {
        if let Node::Element { attrs, children, .. } = el {
            let name = attrs.iter().find(|(n, _)| n == "name");
            if let Some((_, v)) = name {
                if v == key {
                    // text() content: concatenated text nodes.
                    let mut text = String::new();
                    for c in children {
                        if let Node::Text(t) = c {
                            text.push_str(t);
                        }
                    }
                    return Some(text);
                }
            }
        }
    }
    None
}

/// All attribute values for a given attribute name (any element), for feature flags.
pub fn all_attr_values(xml: &str, attr: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(doc) = parse(xml) {
        collect_attr_values(&doc.root, attr, &mut out);
    }
    out
}

fn collect_attr_values(node: &Node, attr: &str, out: &mut Vec<String>) {
    if let Node::Element { attrs, children, .. } = node {
        for (n, v) in attrs {
            if n == attr {
                out.push(v.clone());
            }
        }
        for c in children {
            collect_attr_values(c, attr, out);
        }
    }
}
