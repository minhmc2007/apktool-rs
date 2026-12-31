use crate::res::decoder::ApkInfoState;
use std::io::Write;
use std::path::Path;

fn is_int_scalar(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() {
        return false;
    }
    let mut i = 0;
    if b[i] == b'+' || b[i] == b'-' {
        i += 1;
        if i >= b.len() {
            return false;
        }
    }
    let rest = &s[i..];
    if rest.starts_with("0x") || rest.starts_with("0X") {
        return rest.len() > 2 && rest[2..].chars().all(|c| c.is_ascii_hexdigit() || c == '_');
    }
    if rest.starts_with("0b") || rest.starts_with("0B") {
        return rest.len() > 2 && rest[2..].chars().all(|c| c == '0' || c == '1' || c == '_');
    }
    if rest.starts_with('0')
        && rest.len() > 1
        && rest != "0"
        && rest.chars().all(|c| ('0'..='7').contains(&c) || c == '_')
    {
        return true;
    }
    if rest.chars().all(|c| c.is_ascii_digit() || c == '_')
        && rest.chars().any(|c| c.is_ascii_digit())
    {
        return true;
    }
    if rest.contains(':') {
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() > 1
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || c == '_'))
        {
            return true;
        }
    }
    false
}

fn is_float_scalar(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    if matches!(lower.as_str(), ".inf" | "+.inf" | "-.inf" | ".nan") {
        return true;
    }
    let body = s
        .strip_prefix('+')
        .or_else(|| s.strip_prefix('-'))
        .unwrap_or(s);
    if body.contains(':') && body.contains('.') {
        let parts: Vec<&str> = body.split(':').collect();
        if parts.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_digit() || c == '_' || c == '.')
        }) {
            return true;
        }
    }
    if let Some((mant, exp)) = body.split_once('e').or_else(|| body.split_once('E')) {
        if !mant.contains('.') {
            return false;
        }
        let exp_ok = !exp.is_empty()
            && exp
                .strip_prefix('+')
                .or_else(|| exp.strip_prefix('-'))
                .unwrap_or(exp)
                .chars()
                .all(|c| c.is_ascii_digit() || c == '_');
        if !exp_ok {
            return false;
        }
        return is_float_scalar_mantissa(mant);
    }
    is_float_scalar_mantissa(body)
}

fn is_float_scalar_mantissa(s: &str) -> bool {
    if s.matches('.').count() != 1 {
        return false;
    }
    let mut parts = s.split('.');
    let a = parts.next().unwrap_or("");
    let b = parts.next().unwrap_or("");
    let da = a.chars().all(|c| c.is_ascii_digit() || c == '_');
    let db = b.chars().all(|c| c.is_ascii_digit() || c == '_');
    da && db
        && (!a.is_empty() || !b.is_empty())
        && (a.chars().any(|c| c.is_ascii_digit()) || b.chars().any(|c| c.is_ascii_digit()))
}

fn looks_like_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 8
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && (b[4] == b'-' || b[4] == b'/' || b[4] == b'.')
        && b[5..7].iter().all(|c| c.is_ascii_digit())
}

fn is_implicit_non_string(s: &str) -> bool {
    if s.is_empty() || s == "~" || s.eq_ignore_ascii_case("null") {
        return true;
    }
    let lower = s.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "yes" | "no" | "true" | "false" | "on" | "off"
    ) {
        return true;
    }
    if is_int_scalar(s) || is_float_scalar(s) || looks_like_timestamp(s) {
        return true;
    }
    let Some(first) = s.chars().next() else {
        return true;
    };
    if matches!(
        first,
        '-' | '?'
            | ':'
            | ','
            | '['
            | ']'
            | '{'
            | '}'
            | '#'
            | '&'
            | '*'
            | '!'
            | '|'
            | '>'
            | '\''
            | '"'
            | '%'
            | '@'
            | '`'
    ) {
        return true;
    }
    if s.starts_with(' ') || s.ends_with(' ') || s.starts_with('\t') || s.ends_with('\t') {
        return true;
    }
    if s.contains(": ") || s.contains(" #") || s.ends_with(':') {
        return true;
    }
    if s.chars()
        .any(|c| (c as u32) < 0x20 || c == '\u{7f}' || (0x80..0xA0).contains(&(c as u32)))
    {
        return true;
    }
    if matches!(s, "---" | "...") {
        return true;
    }
    false
}

fn yaml_escape_double(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let c = ch as u32;
        if c > 0xFFFD {
            out.push_str(&format!("\\u{:04x}", c));
        } else if c > 0xD7FF && c < 0xE000 {
            out.push_str(&format!("\\u{:04x}", c));
        } else if c > 0x7E && c != 0x85 && c < 0xA0 {
            out.push_str(&format!("\\u00{:02x}", c));
        } else if c < 0x20 {
            match ch {
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => {
                    if c > 0x0F {
                        out.push_str(&format!("\\u00{:02x}", c));
                    } else {
                        out.push_str(&format!("\\u000{:x}", c));
                    }
                }
            }
        } else {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                _ => out.push(ch),
            }
        }
    }
    out
}

fn yaml_string(s: &str) -> String {
    if s.chars()
        .any(|c| c == '\n' || c == '\r' || c == '\t' || (c as u32) < 0x20)
    {
        return format!("\"{}\"", yaml_escape_double(s));
    }
    if is_implicit_non_string(s) {
        let escaped = if s.contains('\'') {
            s.replace('\'', "''")
        } else {
            s.to_string()
        };
        return format!("'{}'", escaped);
    }
    s.to_string()
}

fn yaml_opt_string(v: Option<&str>) -> String {
    match v {
        None => "null".to_string(),
        Some(s) => yaml_string(s),
    }
}

pub struct ApkInfo {
    pub version: String,
    pub apk_file_name: String,
    pub is_framework_apk: bool,
    pub uses_framework_ids: Vec<u8>,
    pub frame_tag: Option<String>,
    pub sdk_info: [Option<String>; 3],
    pub package_id: Option<u8>,
    pub package_original: Option<String>,
    pub package_renamed: Option<String>,
    pub version_code: Option<String>,
    pub version_name: Option<String>,
    pub shared_library: bool,
    pub sparse_resources: bool,
    pub unknown_files: Vec<(String, String)>,
    pub do_not_compress: Vec<String>,
}

impl ApkInfo {
    pub fn from_state(
        state: &ApkInfoState,
        version: &str,
        apk_file_name: &str,
        do_not_compress: Vec<String>,
        unknown_files: Vec<(String, String)>,
    ) -> ApkInfo {
        ApkInfo {
            version: version.to_string(),
            apk_file_name: apk_file_name.to_string(),
            is_framework_apk: state.is_framework_apk,
            uses_framework_ids: state.uses_framework_ids.clone(),
            frame_tag: state.frame_tag.clone(),
            sdk_info: [
                state.min_sdk_version.clone(),
                state.target_sdk_version.clone(),
                state.max_sdk_version.clone(),
            ],
            package_id: state.package_id,
            package_original: state.package_original.clone(),
            package_renamed: state.package_renamed.clone(),
            version_code: state.version_code.map(|c| c.to_string()),
            version_name: state.version_name.clone(),
            shared_library: state.shared_library,
            sparse_resources: state.sparse_resources,
            unknown_files,
            do_not_compress,
        }
    }

    pub fn save(&self, out_dir: &Path) -> std::io::Result<()> {
        let mut out = String::new();
        out.push_str("!!brut.androlib.meta.MetaInfo\n");

        out.push_str(&format!(
            "apkFileName: {}\n",
            yaml_opt_string(Some(&self.apk_file_name))
        ));
        out.push_str("compressionType: false\n");
        if self.do_not_compress.is_empty() {
            out.push_str("doNotCompress: null\n");
        } else {
            out.push_str("doNotCompress:\n");
            for item in &self.do_not_compress {
                out.push_str(&format!("- {}\n", yaml_string(item)));
            }
        }
        out.push_str(&format!("isFrameworkApk: {}\n", self.is_framework_apk));

        if let Some(original) = self.package_original.as_deref().filter(|s| !s.is_empty()) {
            out.push_str("packageInfo:\n");
            let forced = self
                .package_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "0".to_string());
            out.push_str(&format!("  forcedPackageId: {}\n", yaml_string(&forced)));
            let renamed = self
                .package_renamed
                .as_deref()
                .filter(|r| !r.eq_ignore_ascii_case(original));
            out.push_str(&format!(
                "  renameManifestPackage: {}\n",
                yaml_opt_string(renamed)
            ));
        } else {
            out.push_str("packageInfo: null\n");
        }

        let sdk_names = ["minSdkVersion", "targetSdkVersion", "maxSdkVersion"];
        if self.sdk_info.iter().any(|s| s.is_some()) {
            out.push_str("sdkInfo:\n");
            for (i, val) in self.sdk_info.iter().enumerate() {
                if let Some(v) = val {
                    out.push_str(&format!("  {}: {}\n", sdk_names[i], yaml_string(v)));
                }
            }
        } else {
            out.push_str("sdkInfo: null\n");
        }

        out.push_str(&format!("sharedLibrary: {}\n", self.shared_library));
        out.push_str(&format!("sparseResources: {}\n", self.sparse_resources));

        if self.unknown_files.is_empty() {
            out.push_str("unknownFiles: {}\n");
        } else {
            out.push_str("unknownFiles:\n");
            for (name, value) in &self.unknown_files {
                out.push_str(&format!(
                    "  {}: {}\n",
                    yaml_string(name),
                    yaml_string(value)
                ));
            }
        }

        if self.uses_framework_ids.is_empty() {
            out.push_str("usesFramework: null\n");
        } else {
            out.push_str("usesFramework:\n");
            out.push_str("  ids:\n");
            for id in &self.uses_framework_ids {
                out.push_str(&format!("  - {}\n", id));
            }
            out.push_str(&format!(
                "  tag: {}\n",
                yaml_opt_string(self.frame_tag.as_deref())
            ));
        }

        out.push_str(&format!(
            "version: {}\n",
            yaml_opt_string(Some(&self.version))
        ));

        if self.version_code.is_none() && self.version_name.is_none() {
            out.push_str("versionInfo: null\n");
        } else {
            out.push_str("versionInfo:\n");
            out.push_str(&format!(
                "  versionCode: {}\n",
                yaml_opt_string(self.version_code.as_deref())
            ));
            out.push_str(&format!(
                "  versionName: {}\n",
                yaml_opt_string(self.version_name.as_deref())
            ));
        }

        let path = out_dir.join("apktool.yml");
        let mut f = std::fs::File::create(path)?;
        f.write_all(out.as_bytes())?;
        Ok(())
    }
}
