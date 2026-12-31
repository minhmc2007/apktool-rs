// ResXmlSerializer ported from brut.androlib.res.xml.ResXmlSerializer.
// Preserves the exact indentation, namespace, and escaping behavior.

const XML_PREFIX: &str = "xml";
const XMLNS_PREFIX: &str = "xmlns";
const XML_URI: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_URI: &str = "http://www.w3.org/2000/xmlns/";
const XML_PROLOG: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>";
const LINE_SEP: &str = "\n";

pub struct ResXmlSerializer {
    auto_escape: bool,
    out: String,
    depth: usize,
    pending: bool,
    indent: Vec<bool>,
    element_stack: Vec<(String, String, String)>, // (ns, prefix, name)
    namespace_counts: Vec<usize>,
    namespace_stack: Vec<(String, String)>, // (prefix, uri)
    auto_namespace: usize,
}

impl ResXmlSerializer {
    pub fn new(auto_escape: bool) -> ResXmlSerializer {
        ResXmlSerializer {
            auto_escape,
            out: String::new(),
            depth: 0,
            pending: false,
            indent: vec![false; 4],
            element_stack: Vec::new(),
            namespace_counts: vec![0; 6],
            namespace_stack: Vec::new(),
            auto_namespace: 0,
        }
    }

    pub fn set_output(&mut self) {
        self.out.clear();
        self.depth = 0;
        self.indent = vec![false; 4];
        self.indent[0] = true;
        self.pending = false;
        self.auto_namespace = 0;
        self.namespace_counts = vec![0; 6];
        self.namespace_counts[0] = 3;
        self.namespace_counts[1] = 3;
        self.namespace_stack.clear();
        // Java's base stack: ("", ""), ("xml", XML_URI), ("xmlns", XMLNS_URI) = 3 pairs.
        self.namespace_stack.push(("".into(), "".into()));
        self.namespace_stack.push((XML_PREFIX.into(), XML_URI.into()));
        self.namespace_stack.push((XMLNS_PREFIX.into(), XMLNS_URI.into()));
        self.element_stack.clear();
    }

    pub fn start_document(&mut self) {
        self.write_str(XML_PROLOG);
    }

    pub fn end_document(&mut self) {
        while self.depth > 0 {
            let (ns, _, name) = self.element_stack[self.depth - 1].clone();
            self.end_tag(Some(&ns), &name);
        }
        self.write_str(LINE_SEP);
    }

    pub fn set_prefix(&mut self, prefix: &str, namespace: &str) {
        let prefix = if prefix.is_empty() { "" } else { prefix };
        if Some(prefix.to_string()) == self.get_prefix_internal(namespace, true, false) {
            return;
        }
        let d = self.depth + 1;
        while self.namespace_counts.len() <= d {
            self.namespace_counts.push(0);
        }
        self.namespace_counts[d] += 1;
        self.namespace_stack.push((prefix.to_string(), namespace.to_string()));
    }

    fn get_prefix_internal(&mut self, namespace: &str, include_default: bool, generate: bool) -> Option<String> {
        let d = self.depth + 1;
        while self.namespace_counts.len() <= d {
            self.namespace_counts.push(0);
        }
        let count = self.namespace_counts[d];
        // Java iterates a flat [prefix, uri, prefix, uri, ...] array; the candidate
        // collision check compares against ALL slots (both prefix and uri) above i.
        let mut i = count as i64 * 2 - 2;
        while i >= 0 {
            let idx = (i / 2) as usize;
            let (prefix, uri) = self.namespace_stack[idx].clone();
            if uri == namespace && (include_default || !prefix.is_empty()) {
                let mut candidate = prefix;
                let mut reused = false;
                for j in idx + 1..count {
                    if self.namespace_stack[j].0 == candidate || self.namespace_stack[j].1 == candidate {
                        reused = true;
                        break;
                    }
                }
                if !reused {
                    return Some(candidate);
                }
            }
            i -= 2;
        }
        if !generate {
            return None;
        }
        let prefix = if namespace.is_empty() {
            String::new()
        } else {
            loop {
                let p = format!("n{}", self.auto_namespace);
                self.auto_namespace += 1;
                let mut found = false;
                for j in 0..count {
                    if self.namespace_stack[j].0 == p || self.namespace_stack[j].1 == p {
                        found = true;
                        break;
                    }
                }
                if !found {
                    break p;
                }
            }
        };
        // Java: boolean pending = mPending; mPending = false; setPrefix(...); mPending = pending;
        let pending = self.pending;
        self.pending = false;
        self.set_prefix(&prefix, namespace);
        self.pending = pending;
        Some(prefix)
    }

    pub fn start_tag(&mut self, namespace: Option<&str>, name: &str) {
        self.check(false);
        self.write_indent();

        let prefix = match namespace {
            Some(ns) => self.get_prefix_internal(ns, true, true).unwrap_or_default(),
            None => String::new(),
        };
        self.element_stack
            .push((namespace.unwrap_or("").to_string(), prefix.clone(), name.to_string()));

        self.out.push('<');
        if !prefix.is_empty() {
            self.out.push_str(&prefix);
            self.out.push(':');
        }
        self.out.push_str(name);

        while self.indent.len() <= self.depth {
            self.indent.push(false);
        }
        self.indent[self.depth] = true;
        self.pending = true;
    }

    pub fn end_tag(&mut self, namespace: Option<&str>, name: &str) {
        if !self.pending {
            self.depth -= 1;
        }
        let entry = self.element_stack[self.depth].clone();
        let ns = namespace.unwrap_or("");
        if ns != entry.0 || name != entry.2 {
            panic!("</{{{}}}{}> does not match start.", ns, name);
        }
        if self.pending {
            self.check(true);
            self.depth -= 1;
        } else {
            if self.indent[self.depth + 1] {
                self.write_indent();
            }
            self.out.push_str("</");
            if !entry.1.is_empty() {
                self.out.push_str(&entry.1);
                self.out.push(':');
            }
            self.out.push_str(name);
            self.out.push('>');
        }
        self.element_stack.truncate(self.depth);
        let d = self.depth + 1;
        if d < self.namespace_counts.len() {
            self.namespace_counts.truncate(d + 1);
            self.namespace_counts[d] = self.namespace_counts[d.saturating_sub(1)];
        }
    }

    pub fn attribute(&mut self, namespace: Option<&str>, name: &str, value: &str) {
        if !self.pending {
            panic!("Illegal position for attribute.");
        }
        self.out.push(' ');
        let ns = namespace.unwrap_or("");
        let prefix = if !ns.is_empty() {
            self.get_prefix_internal(ns, false, true).unwrap_or_default()
        } else {
            String::new()
        };
        if !prefix.is_empty() {
            self.out.push_str(&prefix);
            self.out.push(':');
        }
        self.out.push_str(name);
        self.out.push_str("=\"");
        if self.auto_escape {
            let escaped = write_escaped(value, true);
            self.out.push_str(&escaped);
        } else {
            self.out.push_str(value);
        }
        self.out.push('"');
    }

    pub fn text(&mut self, text: &str) {
        self.check(false);
        while self.indent.len() <= self.depth {
            self.indent.push(false);
        }
        self.indent[self.depth] = false;
        if self.auto_escape {
            let escaped = write_escaped(text, false);
            self.out.push_str(&escaped);
        } else {
            self.out.push_str(text);
        }
    }

    pub fn result(&self) -> &str {
        &self.out
    }

    pub fn into_string(self) -> String {
        self.out
    }

    // -----------------------------------------------------------------------
    // Internals
    // -----------------------------------------------------------------------

    fn check(&mut self, close: bool) {
        if !self.pending {
            return;
        }
        let d = self.depth;
        let cur_ns = self.element_stack.last().map(|e| e.0.clone()).unwrap_or_default();
        if self.indent[d] && self.namespace_counts[d] < self.namespace_counts[d + 1] {
            self.write_indent();
            self.out.push(' ');
        }

        self.pending = false;
        self.depth += 1;
        let d = self.depth;
        while self.indent.len() <= d {
            self.indent.push(false);
        }
        self.indent[d] = self.indent[d - 1];

        let start = self.namespace_counts[d - 1];
        let end = self.namespace_counts[d];
        for i in start..end {
            let (prefix, uri) = self.namespace_stack[i].clone();
            self.out.push_str(" xmlns");
            if !prefix.is_empty() {
                self.out.push(':');
                self.out.push_str(&prefix);
            }
            self.out.push_str("=\"");
            if self.auto_escape {
                self.out.push_str(&write_escaped(&uri, true));
            } else {
                self.out.push_str(&uri);
            }
            self.out.push('"');
            let _ = &cur_ns;
        }

        while self.namespace_counts.len() <= d + 1 {
            self.namespace_counts.push(0);
        }
        self.namespace_counts[d + 1] = self.namespace_counts[d];

        if close {
            self.out.push_str(" />");
        } else {
            self.out.push('>');
        }
    }

    fn write_indent(&mut self) {
        self.out.push_str(LINE_SEP);
        let len = self.depth * 4;
        for _ in 0..len {
            self.out.push(' ');
        }
    }

    fn write_str(&mut self, s: &str) {
        self.out.push_str(s);
    }
}

// isPrintableChar ported from brut.util.TextUtils.
pub fn is_printable_char(ch: char) -> bool {
    let c = ch as u32;
    (0x20..=0x7E).contains(&c) || (0xA0..=0xD7FF).contains(&c) || (0xE000..=0xFDCF).contains(&c)
        || (0xFDF0..=0xFFFD).contains(&c)
}

/// writeEscaped ported from ResXmlSerializer.
pub fn write_escaped(s: &str, attr: bool) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut prev2: char = '\0';
    let mut prev: char = '\0';
    let mut i = 0;
    while i < n {
        let ch = chars[i];
        if ch == '\n' {
            if attr {
                out.push_str("&#xA;");
                prev2 = prev;
                prev = ch;
                i += 1;
                continue;
            }
        } else if ch == '\r' {
            if attr {
                out.push_str("&#xD;");
                prev2 = prev;
                prev = ch;
                i += 1;
                continue;
            }
        } else if ch == '\t' {
            if attr {
                out.push_str("&#x9;");
                prev2 = prev;
                prev = ch;
                i += 1;
                continue;
            }
        } else if ch == '"' {
            if attr {
                out.push_str("&quot;");
                prev2 = prev;
                prev = ch;
                i += 1;
                continue;
            }
        } else if ch == '&' {
            out.push_str("&amp;");
            prev2 = prev;
            prev = ch;
            i += 1;
            continue;
        } else if ch == '<' {
            out.push_str("&lt;");
            prev2 = prev;
            prev = ch;
            i += 1;
            continue;
        } else if ch == '>' {
            if prev == ']' && prev2 == ']' {
                out.push_str("&gt;");
                prev2 = prev;
                prev = ch;
                i += 1;
                continue;
            }
        } else if is_printable_char(ch) {
            // fallthrough
        } else if ((ch as u32) >= 0xD800 && (ch as u32) < 0xDC00) && i < n - 1 {
            // Java: valid surrogate pairs are written raw.
            let low = chars[i + 1];
            if (low as u32) >= 0xDC00 && (low as u32) < 0xE000 {
                out.push(ch);
                out.push(low);
                i += 1;
                prev2 = prev;
                prev = ch;
                i += 1;
                continue;
            }
            prev2 = prev;
            prev = ch;
            i += 1;
            continue;
        } else {
            // Java skips unprintable chars and bad surrogates with warnings.
            prev2 = prev;
            prev = ch;
            i += 1;
            continue;
        }
        out.push(ch);
        prev2 = prev;
        prev = ch;
        i += 1;
    }
    out
}
