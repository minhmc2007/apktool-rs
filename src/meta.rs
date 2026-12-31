// apktool.yml writer, ported from brut.androlib.meta.* + brut.yaml.YamlWriter.
use crate::res::decoder::ApkInfoState;
use std::io::Write;
use std::path::Path;

fn yaml_escape(s: &str) -> String {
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

pub struct YamlWriter {
    buf: Vec<u8>,
    indent: usize,
}

impl YamlWriter {
    fn new() -> YamlWriter {
        YamlWriter { buf: Vec::new(), indent: 0 }
    }

    fn indent_str(&self) -> String {
        " ".repeat(self.indent)
    }

    fn write_string(&mut self, key: &str, value: Option<&str>) {
        let val = match value {
            None => "null".to_string(),
            Some(v) => yaml_escape(v),
        };
        let line = format!("{}: {}\n", yaml_escape(key), val);
        let prefix = self.indent_str();
        self.buf.extend_from_slice(prefix.as_bytes());
        self.buf.extend_from_slice(line.as_bytes());
    }

    fn write_int(&mut self, key: &str, value: i64) {
        let line = format!("{}: {}\n", yaml_escape(key), value);
        let prefix = self.indent_str();
        self.buf.extend_from_slice(prefix.as_bytes());
        self.buf.extend_from_slice(line.as_bytes());
    }

    fn write_bool(&mut self, key: &str, value: bool) {
        let line = format!("{}: {}\n", yaml_escape(key), if value { "true" } else { "false" });
        let prefix = self.indent_str();
        self.buf.extend_from_slice(prefix.as_bytes());
        self.buf.extend_from_slice(line.as_bytes());
    }

    fn write_list(&mut self, key: &str, items: &[String]) {
        let prefix = self.indent_str();
        self.buf.extend_from_slice(prefix.as_bytes());
        self.buf.extend_from_slice(format!("{}:\n", yaml_escape(key)).as_bytes());
        for item in items {
            self.buf.extend_from_slice(prefix.as_bytes());
            self.buf.extend_from_slice(format!("- {}\n", item).as_bytes());
        }
    }

    fn write_object_header(&mut self, key: &str) {
        let prefix = self.indent_str();
        self.buf.extend_from_slice(prefix.as_bytes());
        self.buf.extend_from_slice(format!("{}:\n", yaml_escape(key)).as_bytes());
        self.indent += 2;
    }

    fn end_object(&mut self) {
        if self.indent >= 2 {
            self.indent -= 2;
        }
    }
}

pub struct ApkInfo {
    pub version: String,
    pub apk_file_name: String,
    pub uses_framework_ids: Vec<u8>,
    pub frame_tag: Option<String>,
    pub sdk_info: [(bool, String); 3],
    pub version_code: Option<i32>,
    pub version_name: Option<String>,
    pub package_id: Option<u8>,
    pub package_name: Option<String>,
    pub sparse_entries: bool,
    pub compact_entries: bool,
    pub keep_raw_values: bool,
    pub feature_flags: Vec<(String, bool)>,
    pub do_not_compress: Vec<String>,
}

impl ApkInfo {
    pub fn from_state(state: &ApkInfoState, version: &str, apk_file_name: &str, do_not_compress: Vec<String>) -> ApkInfo {
        ApkInfo {
            version: version.to_string(),
            apk_file_name: apk_file_name.to_string(),
            uses_framework_ids: state.uses_framework_ids.clone(),
            frame_tag: state.frame_tag.clone(),
            sdk_info: [
                (state.min_sdk_version.is_some(), state.min_sdk_version.clone().unwrap_or_default()),
                (state.target_sdk_version.is_some(), state.target_sdk_version.clone().unwrap_or_default()),
                (state.max_sdk_version.is_some(), state.max_sdk_version.clone().unwrap_or_default()),
            ],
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
        let mut w = YamlWriter::new();
        w.write_string("version", Some(&self.version));
        w.write_string("apkFileName", Some(&self.apk_file_name));

        if !self.uses_framework_ids.is_empty() {
            w.write_object_header("usesFramework");
            let ids: Vec<String> = self.uses_framework_ids.iter().map(|i| i.to_string()).collect();
            w.write_list("ids", &ids);
            if let Some(tag) = &self.frame_tag {
                w.write_string("tag", Some(tag));
            }
            w.end_object();
        }

        let has_sdk = self.sdk_info.iter().any(|(has, _)| *has);
        if has_sdk {
            w.write_object_header("sdkInfo");
            let names = ["minSdkVersion", "targetSdkVersion", "maxSdkVersion"];
            for (i, (has, value)) in self.sdk_info.iter().enumerate() {
                if *has {
                    w.write_string(names[i], Some(value));
                }
            }
            w.end_object();
        }

        if self.version_code.is_some() || self.version_name.is_some() {
            w.write_object_header("versionInfo");
            if let Some(code) = self.version_code {
                w.write_int("versionCode", code as i64);
            }
            if let Some(name) = &self.version_name {
                w.write_string("versionName", Some(name));
            }
            w.end_object();
        }

        let has_res = self.package_id.is_some()
            || self.package_name.is_some()
            || self.sparse_entries
            || self.compact_entries
            || self.keep_raw_values;
        if has_res {
            w.write_object_header("resourcesInfo");
            if let Some(id) = self.package_id {
                w.write_int("packageId", id as i64);
            }
            if let Some(name) = &self.package_name {
                w.write_string("packageName", Some(name));
            }
            if self.sparse_entries {
                w.write_bool("sparseEntries", true);
            }
            if self.compact_entries {
                w.write_bool("compactEntries", true);
            }
            if self.keep_raw_values {
                w.write_bool("keepRawValues", true);
            }
            w.end_object();
        }

        if !self.feature_flags.is_empty() {
            w.write_object_header("featureFlags");
            for (name, value) in &self.feature_flags {
                w.write_bool(name, *value);
            }
            w.end_object();
        }

        if !self.do_not_compress.is_empty() {
            w.write_list("doNotCompress", &self.do_not_compress);
        }

        let path = out_dir.join("apktool.yml");
        let mut f = std::fs::File::create(path)?;
        f.write_all(&w.buf)?;
        Ok(())
    }
}
