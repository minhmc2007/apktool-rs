use crate::res::decoder::ApkInfoState;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

fn is_printable_char(c: u32) -> bool {
    (0x20..=0x7E).contains(&c)
        || (0xA0..=0xD7FF).contains(&c)
        || (0xE000..=0xFDCF).contains(&c)
        || (0xFDF0..=0xFFFD).contains(&c)
}

fn is_java_whitespace(c: char) -> bool {
    let u = c as u32;
    if (0x09..=0x0D).contains(&u)
        || (0x1C..=0x1F).contains(&u)
        || u == 0x1680
        || (0x2000..=0x2006).contains(&u)
        || (0x2008..=0x200A).contains(&u)
        || u == 0x2028
        || u == 0x2029
        || u == 0x205F
        || u == 0x3000
    {
        return true;
    }
    false
}

fn encode_string(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    let first = s.chars().next().unwrap();
    let last = s.chars().next_back().unwrap();
    let len = s.encode_utf16().count();
    let mut quote = if first == '\''
        || first == '"'
        || is_java_whitespace(first)
        || (len > 1 && is_java_whitespace(last))
    {
        '\''
    } else {
        '\0'
    };
    for c in s.chars() {
        let u = c as u32;
        if u == 0xA0 || u == 0x2028 || u == 0x2029 {
            quote = '"';
            break;
        }
        if u > 0xFFFF || is_printable_char(u) {
            continue;
        }
        quote = '"';
        break;
    }
    if quote == '\'' {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('\'');
        for c in s.chars() {
            if c == '\'' {
                out.push_str("''");
            } else {
                out.push(c);
            }
        }
        out.push('\'');
        out
    } else if quote == '"' {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\0' => out.push_str("\\0"),
                '\u{0007}' => out.push_str("\\a"),
                '\u{0008}' => out.push_str("\\b"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\u{000B}' => out.push_str("\\v"),
                '\u{000C}' => out.push_str("\\f"),
                '\r' => out.push_str("\\r"),
                '\u{001B}' => out.push_str("\\e"),
                '\u{0085}' => out.push_str("\\N"),
                '\u{00A0}' => out.push_str("\\_"),
                '\u{2028}' => out.push_str("\\L"),
                '\u{2029}' => out.push_str("\\P"),
                c => {
                    let u = c as u32;
                    if u > 0xFFFF || is_printable_char(u) {
                        out.push(c);
                    } else {
                        out.push_str(&format!("\\u{:04x}", u));
                    }
                }
            }
        }
        out.push('"');
        out
    } else {
        s.to_string()
    }
}

pub struct ApkInfo {
    pub version: String,
    pub apk_file_name: String,
    pub uses_framework_ids: Vec<u8>,
    pub frame_tag: Option<String>,
    pub uses_library: Vec<String>,
    pub min_sdk_version: Option<String>,
    pub target_sdk_version: Option<String>,
    pub max_sdk_version: Option<String>,
    pub version_code: Option<i32>,
    pub version_name: Option<String>,
    pub package_id: Option<u8>,
    pub package_name: Option<String>,
    pub sparse_entries: bool,
    pub compact_entries: bool,
    pub keep_raw_values: bool,
    pub feature_flags: BTreeSet<String>,
    pub do_not_compress: Vec<String>,
}

impl ApkInfo {
    pub fn from_state(
        state: &ApkInfoState,
        version: &str,
        apk_file_name: &str,
        do_not_compress: Vec<String>,
    ) -> ApkInfo {
        ApkInfo {
            version: version.to_string(),
            apk_file_name: apk_file_name.to_string(),
            uses_framework_ids: state.uses_framework_ids.clone(),
            frame_tag: state.frame_tag.clone(),
            uses_library: state.uses_library.clone(),
            min_sdk_version: state.min_sdk_version.clone(),
            target_sdk_version: state.target_sdk_version.clone(),
            max_sdk_version: state.max_sdk_version.clone(),
            version_code: state.version_code,
            version_name: state.version_name.clone(),
            package_id: state.package_id,
            package_name: state.package_name.clone(),
            sparse_entries: state.sparse_entries,
            compact_entries: state.compact_entries,
            keep_raw_values: state.keep_raw_values,
            feature_flags: state.feature_flags.clone(),
            do_not_compress,
        }
    }

    pub fn save(&self, out_dir: &Path) -> std::io::Result<()> {
        let mut out = String::new();
        out.push_str(&format!("version: {}\n", encode_string(&self.version)));
        out.push_str(&format!(
            "apkFileName: {}\n",
            encode_string(&self.apk_file_name)
        ));
        if !self.uses_framework_ids.is_empty() || self.frame_tag.is_some() {
            out.push_str("usesFramework:\n");
            if !self.uses_framework_ids.is_empty() {
                out.push_str("  ids:\n");
                for id in &self.uses_framework_ids {
                    out.push_str(&format!("  - {}\n", id));
                }
            }
            if let Some(tag) = &self.frame_tag {
                out.push_str(&format!("  tag: {}\n", encode_string(tag)));
            }
        }
        if !self.uses_library.is_empty() {
            out.push_str("usesLibrary:\n");
            for item in &self.uses_library {
                out.push_str(&format!("- {}\n", encode_string(item)));
            }
        }
        if self.min_sdk_version.is_some()
            || self.target_sdk_version.is_some()
            || self.max_sdk_version.is_some()
        {
            out.push_str("sdkInfo:\n");
            if let Some(v) = &self.min_sdk_version {
                out.push_str(&format!("  minSdkVersion: {}\n", encode_string(v)));
            }
            if let Some(v) = &self.target_sdk_version {
                out.push_str(&format!("  targetSdkVersion: {}\n", encode_string(v)));
            }
            if let Some(v) = &self.max_sdk_version {
                out.push_str(&format!("  maxSdkVersion: {}\n", encode_string(v)));
            }
        }
        if self.version_code.is_some() || self.version_name.is_some() {
            out.push_str("versionInfo:\n");
            if let Some(v) = self.version_code {
                out.push_str(&format!("  versionCode: {}\n", v));
            }
            if let Some(v) = &self.version_name {
                out.push_str(&format!("  versionName: {}\n", encode_string(v)));
            }
        }
        if self.package_id.is_some()
            || self.package_name.is_some()
            || self.sparse_entries
            || self.compact_entries
            || self.keep_raw_values
        {
            out.push_str("resourcesInfo:\n");
            if let Some(v) = self.package_id {
                out.push_str(&format!("  packageId: {}\n", v));
            }
            if let Some(v) = &self.package_name {
                out.push_str(&format!("  packageName: {}\n", encode_string(v)));
            }
            if self.sparse_entries {
                out.push_str("  sparseEntries: true\n");
            }
            if self.compact_entries {
                out.push_str("  compactEntries: true\n");
            }
            if self.keep_raw_values {
                out.push_str("  keepRawValues: true\n");
            }
        }
        if !self.feature_flags.is_empty() {
            out.push_str("featureFlags:\n");
            for item in &self.feature_flags {
                out.push_str(&format!("- {}\n", encode_string(item)));
            }
        }
        if !self.do_not_compress.is_empty() {
            out.push_str("doNotCompress:\n");
            for item in &self.do_not_compress {
                out.push_str(&format!("- {}\n", encode_string(item)));
            }
        }
        let path = out_dir.join("apktool.yml");
        let mut f = std::fs::File::create(path)?;
        f.write_all(out.as_bytes())?;
        Ok(())
    }
}
