const XML_PREFIX: &str = "xml";
const XMLNS_PREFIX: &str = "xmlns";
const XML_URI: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_URI: &str = "http://www.w3.org/2000/xmlns/";
const XML_PROLOG: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>";
const LINE_SEP: &str = "\n";

pub struct ResXmlSerializer {
    auto_escape: bool,
    out: String,
    scratch: String,
    depth: usize,
    pending: bool,
    auto_namespace: usize,
    indent: Vec<bool>,
    element_stack: Vec<(Option<String>, String, String)>,
    namespace_counts: Vec<usize>,
    namespace_stack: Vec<(String, String)>,
}

impl ResXmlSerializer {
    pub fn new(auto_escape: bool) -> ResXmlSerializer {
        ResXmlSerializer {
            auto_escape,
            out: String::new(),
            scratch: String::new(),
            depth: 0,
            pending: false,
            auto_namespace: 0,
            indent: vec![false; 4],
            element_stack: Vec::new(),
            namespace_counts: vec![0; 6],
            namespace_stack: Vec::new(),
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
        self.namespace_stack.push((String::new(), String::new()));
        self.namespace_stack
            .push((XML_PREFIX.to_string(), XML_URI.to_string()));
        self.namespace_stack
            .push((XMLNS_PREFIX.to_string(), XMLNS_URI.to_string()));
        self.element_stack.clear();
    }

    pub fn start_document(&mut self) {
        self.out.push_str(XML_PROLOG);
    }

    pub fn end_document(&mut self) {
        while self.depth > 0 {
            let (ns, name) = {
                let e = &self.element_stack[self.depth - 1];
                (e.0.clone(), e.2.clone())
            };
            self.end_tag(ns.as_deref(), &name);
        }
        self.out.push_str(LINE_SEP);
    }

    fn ensure_counts(&mut self, index: usize) {
        if self.namespace_counts.len() <= index {
            self.namespace_counts.resize(index + 1, 0);
        }
    }

    fn ensure_indent(&mut self, index: usize) {
        if self.indent.len() <= index {
            self.indent.resize(index + 4, false);
        }
    }

    fn ensure_namespace_slot(&mut self, index: usize) {
        if self.namespace_stack.len() <= index {
            self.namespace_stack
                .resize(index + 1, (String::new(), String::new()));
        }
    }

    pub fn set_prefix(&mut self, prefix: &str, namespace: &str) {
        self.check(false);
        let prefix = prefix;
        let namespace = namespace;
        if (!prefix.is_empty() && namespace.is_empty())
            || prefix == XML_PREFIX
            || prefix == XMLNS_PREFIX
            || namespace == XML_URI
            || namespace == XMLNS_URI
        {
            return;
        }
        self.ensure_counts(self.depth + 1);
        let count = self.namespace_counts[self.depth + 1];
        for idx in (0..count).rev() {
            if self.namespace_stack[idx].0 == prefix {
                if self.namespace_stack[idx].1 == namespace {
                    return;
                }
                break;
            }
        }
        let i = count;
        self.ensure_namespace_slot(i);
        self.namespace_stack[i] = (prefix.to_string(), namespace.to_string());
        self.namespace_counts[self.depth + 1] = count + 1;
    }

    fn get_prefix_internal(
        &mut self,
        namespace: &str,
        include_default: bool,
        generate: bool,
    ) -> Option<String> {
        self.ensure_counts(self.depth + 1);
        let count = self.namespace_counts[self.depth + 1];
        for idx in (0..count).rev() {
            let (prefix, uri) = &self.namespace_stack[idx];
            if uri == namespace && (include_default || !prefix.is_empty()) {
                let candidate = prefix.clone();
                let mut ok = true;
                for j in idx + 1..count {
                    if self.namespace_stack[j].0 == candidate {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return Some(candidate);
                }
            }
        }
        if !generate {
            return None;
        }
        let prefix = if namespace.is_empty() {
            String::new()
        } else {
            loop {
                let candidate = format!("n{}", self.auto_namespace);
                self.auto_namespace += 1;
                let mut used = false;
                for idx in 0..count {
                    if self.namespace_stack[idx].0 == candidate {
                        used = true;
                        break;
                    }
                }
                if !used {
                    break candidate;
                }
            }
        };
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
        if let Some(ns) = namespace {
            if ns.is_empty() {
                self.ensure_counts(self.depth + 1);
                let start = self.namespace_counts[self.depth];
                let end = self.namespace_counts[self.depth + 1];
                for idx in start..end {
                    let (p, u) = &self.namespace_stack[idx];
                    if p.is_empty() && !u.is_empty() {
                        panic!("Could not set default namespace for elements in no namespace.");
                    }
                }
            }
        }
        if self.element_stack.len() <= self.depth {
            self.element_stack
                .resize(self.depth + 1, (None, String::new(), String::new()));
        }
        self.element_stack[self.depth] = (
            namespace.map(|s| s.to_string()),
            prefix.clone(),
            name.to_string(),
        );
        self.out.push('<');
        if !prefix.is_empty() {
            self.out.push_str(&prefix);
            self.out.push(':');
        }
        self.out.push_str(name);
        self.ensure_indent(self.depth);
        self.indent[self.depth] = true;
        self.pending = true;
    }

    pub fn end_tag(&mut self, namespace: Option<&str>, name: &str) {
        if !self.pending {
            self.depth -= 1;
        }
        let depth = self.depth;
        let matches = match self.element_stack.get(depth) {
            Some((stored_ns, _, stored_name)) => {
                let ns_match = match (namespace, stored_ns.as_deref()) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                };
                ns_match && stored_name == name
            }
            None => false,
        };
        if !matches {
            panic!(
                "</{{{}}}{}> does not match start.",
                namespace.unwrap_or("null"),
                name
            );
        }
        if self.pending {
            self.check(true);
            self.depth -= 1;
        } else {
            self.ensure_indent(depth + 1);
            if self.indent[depth + 1] {
                self.write_indent();
            }
            self.out.push_str("</");
            if let Some((_, stored_prefix, _)) = self.element_stack.get(depth) {
                if !stored_prefix.is_empty() {
                    self.out.push_str(stored_prefix);
                    self.out.push(':');
                }
            }
            self.out.push_str(name);
            self.out.push('>');
        }
        self.ensure_counts(self.depth + 1);
        self.namespace_counts[self.depth + 1] = self.namespace_counts[self.depth];
    }

    pub fn attribute(&mut self, namespace: Option<&str>, name: &str, value: &str) {
        if !self.pending {
            panic!("Illegal position for attribute.");
        }
        let ns = namespace.unwrap_or("");
        self.out.push(' ');
        let prefix = if ns.is_empty() {
            String::new()
        } else {
            self.get_prefix_internal(ns, false, true)
                .unwrap_or_default()
        };
        if !prefix.is_empty() {
            self.out.push_str(&prefix);
            self.out.push(':');
        }
        self.out.push_str(name);
        self.out.push_str("=\"");
        if self.auto_escape {
            push_escaped(&mut self.out, value, true);
        } else {
            self.out.push_str(value);
        }
        self.out.push('"');
    }

    pub fn text(&mut self, text: &str) {
        self.check(false);
        self.ensure_indent(self.depth);
        self.indent[self.depth] = false;
        if self.auto_escape {
            push_escaped(&mut self.out, text, false);
        } else {
            self.out.push_str(text);
        }
    }

    pub(crate) fn text_encoded<F: FnOnce(&mut String)>(&mut self, always: bool, f: F) {
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.clear();
        f(&mut scratch);
        if always || !scratch.is_empty() {
            self.text(&scratch);
        }
        self.scratch = scratch;
    }

    pub(crate) fn text_direct<F: FnOnce(&mut String)>(&mut self, f: F) {
        debug_assert!(!self.auto_escape);
        self.check(false);
        self.ensure_indent(self.depth);
        self.indent[self.depth] = false;
        f(&mut self.out);
    }

    pub fn result(&self) -> &str {
        &self.out
    }

    pub fn into_string(self) -> String {
        self.out
    }

    fn check(&mut self, close: bool) {
        if !self.pending {
            return;
        }
        self.ensure_counts(self.depth + 1);
        if self.indent[self.depth]
            && self.namespace_counts[self.depth] < self.namespace_counts[self.depth + 1]
        {
            self.write_indent();
            self.out.push(' ');
        }
        self.pending = false;
        self.depth += 1;
        self.ensure_indent(self.depth);
        self.indent[self.depth] = self.indent[self.depth - 1];
        let start = self.namespace_counts[self.depth - 1];
        let end = self.namespace_counts[self.depth];
        for i in start..end {
            let (prefix, uri) = self.namespace_stack[i].clone();
            self.out.push_str(" xmlns");
            if !prefix.is_empty() {
                self.out.push(':');
                self.out.push_str(&prefix);
            } else {
                let namespace = self
                    .element_stack
                    .get(self.depth - 1)
                    .and_then(|e| e.0.clone());
                if let Some(ns) = namespace {
                    if ns.is_empty() && !uri.is_empty() {
                        panic!("Could not set default namespace for elements in no namespace.");
                    }
                }
            }
            self.out.push_str("=\"");
            if self.auto_escape {
                push_escaped(&mut self.out, &uri, true);
            } else {
                self.out.push_str(&uri);
            }
            self.out.push('"');
        }
        self.ensure_counts(self.depth + 1);
        self.namespace_counts[self.depth + 1] = self.namespace_counts[self.depth];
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
}

pub fn is_printable_char(ch: char) -> bool {
    crate::res::encoder::is_printable_u32(ch as u32)
}

pub fn write_escaped(s: &str, attr: bool) -> String {
    let mut out = String::with_capacity(s.len());
    push_escaped(&mut out, s, attr);
    out
}
fn push_escaped(out: &mut String, s: &str, attr: bool) {
    let mut prev2 = '\0';
    let mut prev = '\0';
    for ch in s.chars() {
        if (ch as u32) > 0xFFFF {
            out.push(ch);
            prev2 = prev;
            prev = ch;
            continue;
        }
        match ch {
            '\n' if attr => out.push_str("&#xA;"),
            '\r' if attr => out.push_str("&#xD;"),
            '\t' if attr => out.push_str("&#x9;"),
            '"' if attr => out.push_str("&quot;"),
            '\n' | '\r' | '\t' | '"' => out.push(ch),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' if prev == ']' && prev2 == ']' => out.push_str("&gt;"),
            c if is_printable_char(c) => out.push(c),
            _ => {}
        }
        prev2 = prev;
        prev = ch;
    }
}
