// ResDecoder ported from brut.androlib.res.ResDecoder + ResFileDecoder + Framework.
use crate::res::arsc::ArscParser;
use crate::res::axml::{AxmlDecoder, EventHandler, HandlerEvent};
use crate::res::serializer::ResXmlSerializer;
use crate::res::table::*;
use crate::res::values::*;
use crate::res::xmltext;
use crate::zip::ZipFile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct DecodeConfig {
    pub force: bool,
    pub frame_path: Option<String>,
    pub frame_tag: Option<String>,
    pub no_assets: bool,
    pub no_res: bool,
    pub no_src: bool,
    pub ignore_raw_values: bool,
    pub keep_broken_res: bool,
    pub only_manifest: bool,
    pub analysis_mode: bool,
    pub resolve_mode: ResolveMode,
    pub version: String,
    #[doc(hidden)]
    pub jobs: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ResolveMode {
    Default,
    Greedy,
    Lazy,
}

impl DecodeConfig {
    pub fn is_decode_resolve_lazy(&self) -> bool {
        self.resolve_mode == ResolveMode::Lazy
    }
    pub fn is_decode_resolve_greedy(&self) -> bool {
        self.resolve_mode == ResolveMode::Greedy
    }
}

pub struct ApkInfoState {
    pub uses_framework_ids: Vec<u8>,
    pub frame_tag: Option<String>,
    pub package_name: Option<String>,
    pub package_id: Option<u8>,
    pub sparse_entries: bool,
    pub compact_entries: bool,
    pub keep_raw_values: bool,
    pub min_sdk_version: Option<String>,
    pub target_sdk_version: Option<String>,
    pub max_sdk_version: Option<String>,
    pub version_code: Option<i32>,
    pub version_name: Option<String>,
    pub feature_flags: Vec<(String, bool)>,
}

impl ApkInfoState {
    pub fn new() -> ApkInfoState {
        ApkInfoState {
            uses_framework_ids: Vec::new(),
            frame_tag: None,
            package_name: None,
            package_id: None,
            sparse_entries: false,
            compact_entries: false,
            keep_raw_values: false,
            min_sdk_version: None,
            target_sdk_version: None,
            max_sdk_version: None,
            version_code: None,
            version_name: None,
            feature_flags: Vec::new(),
        }
    }
}

pub struct ResDecoder<'a> {
    pub table: ResTable,
    pub zip: &'a ZipFile,
    pub out_dir: PathBuf,
    pub config: DecodeConfig,
    pub info: ApkInfoState,
    pub res_file_map: HashMap<String, String>,
    framework_loaded: bool,
    pub first_error: Option<String>,
}

impl<'a> ResDecoder<'a> {
    pub fn new(zip: &'a ZipFile, out_dir: &Path, config: DecodeConfig) -> ResDecoder<'a> {
        ResDecoder {
            table: ResTable::new(),
            zip,
            out_dir: out_dir.to_path_buf(),
            config,
            info: ApkInfoState::new(),
            res_file_map: HashMap::new(),
            framework_loaded: false,
            first_error: None,
        }
    }

    pub fn load_table(&mut self) -> Result<(), String> {
        let arsc = self
            .zip
            .read("resources.arsc")
            .map_err(|e| format!("Could not load resources.arsc: {}", e))?;
        let keep_broken = self.config.keep_broken_res;
        let greedy = self.config.is_decode_resolve_greedy();
        let mut parser = ArscParser::new(keep_broken, greedy);
        parser.parse(&arsc)?;
        self.table = parser.table;
        self.info.sparse_entries = self.table.has_sparse;
        self.info.compact_entries = self.table.has_compact;

        // Select main package group.
        if self.table.package_groups.is_empty() {
            let gi = self.table.add_package_group(0, "".to_string(), false)?;
            self.table.main_group = Some(gi);
        } else if let Some(gi) = self.table.get_package_group_index(APP_PACKAGE_ID) {
            self.table.main_group = Some(gi);
        } else {
            self.table.main_group = Some(0);
        }
        Ok(())
    }

    /// Loads the framework package when references to it exist.
    pub fn ensure_framework(&mut self) -> Result<(), String> {
        if self.framework_loaded {
            return Ok(());
        }
        if self.table.get_package_group_index(SYS_PACKAGE_ID).is_some() {
            self.framework_loaded = true;
            return Ok(());
        }
        let path = framework_apk_path(self.config.frame_path.as_deref(), self.config.frame_tag.as_deref());
        let path = match path {
            Some(p) => p,
            None => return Err("Framework not found".into()),
        };
        let fw_zip = ZipFile::open(&path).map_err(|e| format!("Could not open framework: {} ({})", e, path.display()))?;
        let arsc = fw_zip
            .read("resources.arsc")
            .map_err(|e| format!("Framework has no resources.arsc: {}", e))?;
        let mut parser = ArscParser::new(true, true);
        parser.parse(&arsc)?;
        // Merge the framework package groups into the app table.
        let groups = parser.table.package_groups;
        for g in groups {
            let gi = self.table.add_package_group(g.id, g.name.clone(), true)?;
            self.table.package_groups[gi] = g;
        }
        self.framework_loaded = true;
        if !self.info.uses_framework_ids.contains(&SYS_PACKAGE_ID) {
            self.info.uses_framework_ids.push(SYS_PACKAGE_ID);
        }
        Ok(())
    }

    /// Scans entry values recursively for references; loads framework if pkg 0x01 is hit.
    fn scan_refs_and_load_framework(&mut self) -> Result<(), String> {
        let ids = self.collect_value_refs();
        let mut needs_framework = false;
        for id in ids {
            let pkg = pkg_of(id);
            if pkg == SYS_PACKAGE_ID {
                needs_framework = true;
            } else if pkg != 0 && pkg != 0xFF && self.table.get_package_group_index(pkg).is_none() {
                // Unresolvable package reference: apktool would throw when resolving.
                // We resolve to null instead.
            }
        }
        if needs_framework {
            self.ensure_framework()?;
        }
        Ok(())
    }

    fn collect_value_refs(&self) -> Vec<u32> {
        let mut out = Vec::new();
        if let Some(gi) = self.table.main_group {
            let group = &self.table.package_groups[gi];
            let app_pkg = group.base();
            let is_sys = group.id == SYS_PACKAGE_ID;
            let entries: Vec<&ResEntry> = if is_sys {
                group.list_entries()
            } else {
                app_pkg.list_entries()
            };
            for entry in entries {
                collect_refs_from_value(&entry.value, &mut out);
            }
        }
        out
    }

    /// ResDecoder.decodeResources
    pub fn decode_resources(&mut self) -> Result<(), String> {
        self.load_table()?;
        self.scan_refs_and_load_framework()?;
        self.resolve_keys()?;

        // Decode file resources.
        self.decode_file_resources()?;

        // Generate values XMLs (auto-escaping disabled).
        self.generate_values_xmls()?;
        self.generate_public_xml()?;
        self.generate_staging_xmls()?;
        self.generate_overlayable_xml()?;
        Ok(())
    }

    fn resolve_keys(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let skip_unresolved = self.config.is_decode_resolve_lazy();
        let group_id = self.table.package_groups[gi].id;

        // Gather all (res_id, key_id) style items and enum/flag symbol keys first to
        // avoid borrow issues, then resolve and inject.
        let mut style_keys: Vec<(u32, u32)> = Vec::new(); // (entry res id, item key id)
        let mut symbol_keys: Vec<(u32, u32)> = Vec::new(); // (attr entry res id, symbol key id)

        let group = &self.table.package_groups[gi];
        let entries: Vec<(u32, ResValue)> = if group_id == SYS_PACKAGE_ID {
            group.list_entries().iter().map(|e| (e.res_id, e.value.clone())).collect()
        } else {
            group.base().list_entries().iter().map(|e| (e.res_id, e.value.clone())).collect()
        };

        for (res_id, value) in &entries {
            if let ResValue::Bag(bag) = value {
                match bag {
                    BagValue::Attr(a) => {
                        for s in &a.symbols {
                            symbol_keys.push((*res_id, s.key_id));
                        }
                    }
                    BagValue::Style(style) => {
                        for (grp, key_id, _) in &style.items {
                            style_keys.push((*res_id, *key_id));
                            let _ = grp;
                        }
                    }
                    _ => {}
                }
            }
        }

        for (entry_id, key_id) in symbol_keys {
            let fixed = fix_id(group_id, key_id);
            if self.table.resolve_spec(fixed).is_some() {
                continue;
            }
            if skip_unresolved || pkg_of(key_id) != group_id {
                continue;
            }
            self.inject_dummy(key_id, "id", ResValue::CustomId);
        }
        for (entry_id, key_id) in style_keys {
            let fixed = fix_id(group_id, key_id);
            if self.table.resolve_entry(fixed).is_some() {
                continue;
            }
            if skip_unresolved || pkg_of(key_id) != group_id {
                continue;
            }
            self.inject_dummy(key_id, "attr", ResValue::Bag(BagValue::Attr(AttrData::default_attr())));
        }
        Ok(())
    }

    fn inject_dummy(&mut self, key_id: u32, type_name: &str, value: ResValue) {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return,
        };
        let group_id = self.table.package_groups[gi].id;
        let type_id = type_of(key_id);
        let entry_id = entry_of(key_id);
        let pkg = self.table.package_groups[gi].base_mut();
        if !pkg.type_specs.contains_key(&type_id) {
            let _ = pkg.add_type_spec(type_id, type_name);
            pkg.add_type(type_id, "");
        }
        let name = format!("{}0x{:08x}", DUMMY_PREFIX, key_id);
        let _ = pkg.add_entry_spec(group_id, type_id, entry_id, &name);
        let _ = pkg.add_entry(group_id, type_id, entry_id, "", value);
    }

    fn decode_file_resources(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let group_id = self.table.package_groups[gi].id;
        let entries: Vec<(u32, String, String, ResValue)> = {
            let group = &self.table.package_groups[gi];
            let app_pkg = group.base();
            let list: Vec<&ResEntry> = if group_id == SYS_PACKAGE_ID {
                group.list_entries()
            } else {
                app_pkg.list_entries()
            };
            list.iter()
                .map(|e| {
                    let type_name = group
                        .base()
                        .type_specs
                        .get(&e.type_id)
                        .map(|t| t.name.clone())
                        .unwrap_or_default();
                    (e.res_id, type_name, e.qualifiers.clone(), e.value.clone())
                })
                .collect()
        };

        for (res_id, type_name, qualifiers, value) in entries {
            if let ResValue::FileRef { path } = value {
                // If the file doesn't exist, fall back to a string value.
                if !self.zip.contains(&path) {
                    let gi = self.table.main_group.unwrap();
                    let pkg = self.table.package_groups[gi].base_mut();
                    if let Some(entry) = pkg.entries.get_mut(&(res_id, qualifiers.clone())) {
                        entry.value = ResValue::Str {
                            text: crate::res::stringpool::Text::Raw(path.clone()),
                        };
                    }
                    continue;
                }

                let ext = if path.ends_with(".9.png") {
                    "9.png".to_string()
                } else {
                    match path.rfind('.') {
                        Some(idx) => path[idx + 1..].to_lowercase(),
                        None => String::new(),
                    }
                };

                let mut decoder_type = "raw";
                if !ext.is_empty() && type_name != "raw" {
                    match ext.as_str() {
                        "xml" | "xsd" => decoder_type = "xml",
                        "9.png" => decoder_type = "png9",
                        _ => {}
                    }
                }

                let name = match self.table.resolve_spec(res_id) {
                    Some(spec) => spec.name.clone(),
                    None => continue,
                };
                let out_rel = format!(
                    "res/{}{}/{}{}",
                    type_name,
                    qualifiers,
                    name,
                    if ext.is_empty() { String::new() } else { format!(".{}", ext) }
                );
                self.res_file_map.insert(path.clone(), out_rel.clone());

                let data = match self.zip.read(&path) {
                    Ok(d) => d,
                    Err(_) => continue,
                };

                let out_path = self.out_dir.join(&out_rel);
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }

                let mut decode_failed = false;
                match decoder_type {
                    "xml" => {
                        let mut serial = ResXmlSerializer::new(true);
                        let mut dec = AxmlDecoder::new(&self.table, self.config.ignore_raw_values, self.config.is_decode_resolve_lazy());
                        match dec.decode(&data, &mut serial, None) {
                            Ok(_) => {
                                let _ = std::fs::write(&out_path, serial.result().as_bytes());
                            }
                            Err(_) => {
                                decode_failed = true;
                            }
                        }
                    }
                    "png9" => {
                        match crate::res::ninepatch::decode_nine_patch(&data) {
                            Some(png_data) => {
                                let _ = std::fs::write(&out_path, &png_data);
                            }
                            None => {
                                // Not a 9-patch: raw copy.
                                let _ = std::fs::write(&out_path, &data);
                            }
                        }
                    }
                    _ => {
                        let _ = std::fs::write(&out_path, &data);
                    }
                }
                if decode_failed {
                    // Raw XML fallback.
                    let _ = std::fs::write(&out_path, &data);
                }

                // Apply pending attr injections/mutations from AXML decode.
                self.apply_pending_attr_changes();
            }
        }
        Ok(())
    }

    fn apply_pending_attr_changes(&mut self) {
        let mutations = crate::res::axml::take_pending_attr_mutations();
        for (name_id, value_type) in mutations {
            self.table.add_value_type_to_attr(name_id, value_type);
        }
        let injections = crate::res::axml::take_pending_injections();
        for (name_id, name) in injections {
            let gi = match self.table.main_group {
                Some(gi) => gi,
                None => continue,
            };
            let group_id = self.table.package_groups[gi].id;
            if pkg_of(name_id) != group_id {
                continue;
            }
            if self.table.resolve_spec(name_id).is_some() {
                continue;
            }
            let type_id = type_of(name_id);
            let entry_id = entry_of(name_id);
            {
                let pkg = self.table.package_groups[gi].base_mut();
                if !pkg.type_specs.contains_key(&type_id) {
                    let _ = pkg.add_type_spec(type_id, "attr");
                    pkg.add_type(type_id, "");
                }
            }
            let final_name = if name.is_empty() {
                format!("{}0x{:08x}", DUMMY_PREFIX, name_id)
            } else {
                name
            };
            let pkg = self.table.package_groups[gi].base_mut();
            let _ = pkg.add_entry_spec(group_id, type_id, entry_id, &final_name);
            let _ = pkg.add_entry(
                group_id,
                type_id,
                entry_id,
                "",
                ResValue::Bag(BagValue::Attr(AttrData::default_attr())),
            );
        }
    }

    fn generate_values_xmls(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let group_id = self.table.package_groups[gi].id;
        let group = &self.table.package_groups[gi];
        let app_pkg = group.base();
        let list: Vec<&ResEntry> = if group_id == SYS_PACKAGE_ID {
            group.list_entries()
        } else {
            app_pkg.list_entries()
        };

        // Group entries by type name + qualifiers.
        let mut entries_map: HashMap<(String, String), Vec<(u32, String, String, ResValue)>> = HashMap::new();
        for entry in list {
            let is_serializable = match &entry.value {
                ResValue::FileRef { .. } => false,
                _ => true,
            };
            let is_alias = group.base().aliases.contains_key(&entry.res_id);
            if !is_serializable || is_alias {
                continue;
            }
            let type_name = app_pkg
                .type_specs
                .get(&entry.type_id)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            let name = match group.get_entry_spec(entry.type_id, entry.id) {
                Some(spec) => spec.name.clone(),
                None => match self.table.resolve_spec(entry.res_id) {
                    Some(spec) => spec.name.clone(),
                    None => continue,
                },
            };
            let key = (type_name.clone(), entry.qualifiers.clone());
            entries_map
                .entry(key)
                .or_default()
                .push((entry.res_id, type_name, name, entry.value.clone()));
        }

        let mut keys: Vec<(String, String)> = entries_map.keys().cloned().collect();
        keys.sort();
        for key in keys {
            let (type_name, qualifiers) = key.clone();
            let mut entries = entries_map.remove(&key).unwrap();
            entries.sort_by_key(|(id, ..)| *id);

            let file_stem = if type_name.ends_with('s') {
                type_name.clone()
            } else if type_name == "^attr-private" {
                "attrs-private".to_string()
            } else {
                format!("{}s", type_name)
            };
            let out_rel = format!("res/values{}/{}.xml", qualifiers, file_stem);
            let out_path = self.out_dir.join(&out_rel);
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }

            let mut serial = ResXmlSerializer::new(false);
            serial.set_output();
            serial.start_document();
            serial.start_tag(None, "resources");
            for (res_id, type_name, entry_name, value) in &entries {
                let ctx = EntryCtx {
                    type_name: type_name.clone(),
                    entry_name: entry_name.clone(),
                    res_id: *res_id,
                };
                match value {
                    ResValue::Bag(bag) => bag.serialize_to_values_xml(&mut serial, &self.table, &ctx),
                    other => other.serialize_to_values_xml(&mut serial, &self.table, &ctx),
                }
            }
            serial.end_tag(None, "resources");
            serial.end_document();
            let _ = std::fs::write(&out_path, serial.result().as_bytes());
        }
        Ok(())
    }

    fn generate_public_xml(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let group = &self.table.package_groups[gi];
        let app_pkg = group.base();
        let mut specs: Vec<(u32, String, String)> = app_pkg
            .list_entry_specs()
            .iter()
            .map(|spec| {
                let type_name = app_pkg
                    .type_specs
                    .get(&spec.type_id)
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                (spec.res_id, type_name, spec.name.clone())
            })
            .collect();
        specs.sort_by_key(|(id, ..)| *id);

        let out_path = self.out_dir.join("res/values/public.xml");
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut serial = ResXmlSerializer::new(false);
        serial.set_output();
        serial.start_document();
        serial.start_tag(None, "resources");
        for (res_id, type_name, name) in &specs {
            serial.start_tag(None, "public");
            serial.attribute(None, "type", type_name);
            serial.attribute(None, "name", name);
            serial.attribute(None, "id", &format!("0x{:08x}", res_id));
            serial.end_tag(None, "public");
        }
        serial.end_tag(None, "resources");
        serial.end_document();
        let _ = std::fs::write(&out_path, serial.result().as_bytes());
        Ok(())
    }

    fn generate_staging_xmls(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        if self.table.package_groups[gi].id != SYS_PACKAGE_ID {
            return Ok(());
        }
        // Sub-packages with staged aliases are only relevant for split framework tables.
        let group = &self.table.package_groups[gi];
        let mut sub_specs: Vec<(u32, u8, u16, String, String)> = Vec::new();
        for pkg in group.packages.iter().skip(1) {
            for spec in pkg.list_entry_specs() {
                let type_name = pkg
                    .type_specs
                    .get(&spec.type_id)
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                sub_specs.push((spec.res_id, spec.type_id, spec.id as u16, spec.name.clone(), type_name));
            }
        }
        if sub_specs.is_empty() {
            return Ok(());
        }
        sub_specs.sort_by_key(|(id, ..)| *id);

        let mut staging_groups: Vec<(u8, String, Vec<(u16, String)>)> = Vec::new();
        let mut final_groups: Vec<(u8, String, Vec<(u16, String)>)> = Vec::new();
        for (res_id, type_id, entry_id, name, type_name) in &sub_specs {
            let is_alias = group.base().aliases.contains_key(res_id);
            let target = if is_alias { &mut final_groups } else { &mut staging_groups };
            match target.last_mut() {
                Some(last) if last.0 == *type_id && last.1 == *type_name => {
                    last.2.push((*entry_id, name.clone()));
                }
                _ => {
                    target.push((*type_id, type_name.clone(), vec![(*entry_id, name.clone())]));
                }
            }
        }

        if !staging_groups.is_empty() {
            self.write_staging_xml("res/values/public-staging.xml", "staging-public-group", &staging_groups)?;
        }
        if !final_groups.is_empty() {
            self.write_staging_xml("res/values/public-final.xml", "staging-public-group-final", &final_groups)?;
        }
        Ok(())
    }

    fn write_staging_xml(
        &mut self,
        out_rel: &str,
        group_tag: &str,
        groups: &[(u8, String, Vec<(u16, String)>)],
    ) -> Result<(), String> {
        let out_path = self.out_dir.join(out_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let gi = self.table.main_group.unwrap();
        let pkg_id = self.table.package_groups[gi].id;
        let mut serial = ResXmlSerializer::new(false);
        serial.set_output();
        serial.start_document();
        serial.start_tag(None, "resources");
        for (type_id, type_name, entries) in groups {
            serial.start_tag(None, group_tag);
            serial.attribute(None, "type", type_name);
            serial.attribute(None, "first-id", &format!("0x{:08x}", res_id_of(pkg_id, *type_id, 0)));
            let mut last_entry_id = 0u16;
            for (entry_id, name) in entries {
                while {
                    last_entry_id += 1;
                    last_entry_id < *entry_id
                } {
                    serial.start_tag(None, "public");
                    serial.attribute(None, "name", "removed_");
                    serial.end_tag(None, "public");
                }
                serial.start_tag(None, "public");
                serial.attribute(None, "name", name);
                serial.end_tag(None, "public");
            }
            serial.end_tag(None, group_tag);
        }
        serial.end_tag(None, "resources");
        serial.end_document();
        let _ = std::fs::write(&out_path, serial.result().as_bytes());
        Ok(())
    }

    fn generate_overlayable_xml(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let group = &self.table.package_groups[gi];
        let app_pkg = group.base();
        if app_pkg.overlayables.is_empty() {
            return Ok(());
        }
        let mut overlayables = app_pkg.overlayables.clone();
        overlayables.sort_by(|a, b| a.name.cmp(&b.name));

        let out_path = self.out_dir.join("res/values/overlayable.xml");
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut serial = ResXmlSerializer::new(false);
        serial.set_output();
        serial.start_document();
        serial.start_tag(None, "resources");
        for o in &overlayables {
            serial.start_tag(None, "overlayable");
            serial.attribute(None, "name", &o.name);
            serial.attribute(None, "actor", &o.actor);
            for (flags, entries) in &o.policies {
                serial.start_tag(None, "policy");
                let policy = policy_names(*flags);
                serial.attribute(None, "type", &policy);
                for res_id in entries {
                    let spec = self.table.resolve_spec(*res_id);
                    if let Some(spec) = spec {
                        serial.start_tag(None, "item");
                        serial.attribute(None, "type", &self.table.resolve_spec_type_name(*res_id).unwrap_or_default());
                        serial.attribute(None, "name", &spec.name);
                        serial.end_tag(None, "item");
                    }
                }
                serial.end_tag(None, "policy");
            }
            serial.end_tag(None, "overlayable");
        }
        serial.end_tag(None, "resources");
        serial.end_document();
        let _ = std::fs::write(&out_path, serial.result().as_bytes());
        Ok(())
    }

    /// ResDecoder.decodeManifest
    pub fn decode_manifest(&mut self) -> Result<(), String> {
        if std::env::var("APKTOOL_DEBUG").is_ok() { eprintln!("manifest: stage 0"); }
        // Framework requirement scan on the manifest's AXML.
        let data = self
            .zip
            .read("AndroidManifest.xml")
            .map_err(|e| format!("Could not read AndroidManifest.xml: {}", e))?;
        let refs = crate::res::axml_scan::scan_refs(&data);
        if refs.iter().any(|&id| pkg_of(id) == SYS_PACKAGE_ID) {
            self.ensure_framework()?;
        }

        if std::env::var("APKTOOL_DEBUG").is_ok() { eprintln!("manifest: stage 1 (framework loaded)"); }
        let mut handler = ManifestHandler::new();
        let mut serial = ResXmlSerializer::new(true);
        let result;
        {
            let mut dec = AxmlDecoder::new(&self.table, self.config.ignore_raw_values, self.config.is_decode_resolve_lazy());
            handler.hide_sdk_info = !self.config.analysis_mode;
            result = dec.decode(&data, &mut serial, Some(&mut handler))?;
        }
        let manifest_path = self.out_dir.join("AndroidManifest.xml");
        let _ = std::fs::write(&manifest_path, serial.result().as_bytes());
        if result.has_raw_values {
            self.info.keep_raw_values = true;
        }

        // Apply pending attr mutations from the manifest decode.
        self.apply_pending_attr_changes();

        if std::env::var("APKTOOL_DEBUG").is_ok() { eprintln!("manifest: stage 2 (decoded)"); }
        // Update apk info from the handler.
        self.info.version_code = handler.version_code;
        self.info.version_name = handler.version_name;
        self.info.min_sdk_version = handler.min_sdk;
        self.info.target_sdk_version = handler.target_sdk;
        self.info.max_sdk_version = handler.max_sdk;
        self.info.package_name = handler.package_name.clone();

        // Package id / name from resources.
        if let Some(gi) = self.table.main_group {
            let group = &self.table.package_groups[gi];
            self.info.package_id = Some(group.id);
            let resources_package = group.name.clone();
            let manifest_package = self.info.package_name.clone();
            if !resources_package.is_empty() && Some(&resources_package) != manifest_package.as_ref() {
                self.info.package_name = Some(resources_package);
            } else {
                self.info.package_name = None;
            }

            // Resolve sdkInfo from resources.
            let min = self.info.min_sdk_version.clone();
            if let Some(min) = min {
                if min.contains('@') {
                    if let Some(v) = self.pull_value_from("res/values/integers.xml", "integer", &min) {
                        self.info.min_sdk_version = Some(v);
                    }
                }
            }
            let target = self.info.target_sdk_version.clone();
            if let Some(target) = target {
                if target.contains('@') {
                    if let Some(v) = self.pull_value_from("res/values/integers.xml", "integer", &target) {
                        self.info.target_sdk_version = Some(v);
                    }
                }
            }
            let max = self.info.max_sdk_version.clone();
            if let Some(max) = max {
                if max.contains('@') {
                    if let Some(v) = self.pull_value_from("res/values/integers.xml", "integer", &max) {
                        self.info.max_sdk_version = Some(v);
                    }
                }
            }
            let version_name = self.info.version_name.clone();
            if let Some(vn) = version_name {
                if vn.contains('@') {
                    if let Some(v) = self.pull_value_from("res/values/strings.xml", "string", &vn) {
                        self.info.version_name = Some(v);
                    }
                }
            }

            // Record framework package IDs.
            let mut frame_ids: Vec<u8> = self.table.frame_package_ids.clone();
            frame_ids.sort();
            for id in frame_ids {
                if !self.info.uses_framework_ids.contains(&id) {
                    self.info.uses_framework_ids.push(id);
                }
            }
            if !self.info.uses_framework_ids.is_empty() {
                self.info.frame_tag = self.config.frame_tag.clone();
            }
        }

        if std::env::var("APKTOOL_DEBUG").is_ok() { eprintln!("manifest: stage 3 (info)"); }
        // Remove versionCode/versionName from the manifest (DOM rewrite).
        if !self.config.analysis_mode {
            let xml = match std::fs::read_to_string(&manifest_path) {
                Ok(x) => x,
                Err(_) => return Ok(()),
            };
            let mut doc = match xmltext::parse(&xml) {
                Ok(d) => d,
                Err(_) => return Ok(()),
            };
            let mut changed = false;
            changed |= xmltext::remove_root_attr(&mut doc, "android:versionCode");
            changed |= xmltext::remove_root_attr(&mut doc, "android:versionName");
            if changed {
                let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
                out.push_str(&xmltext::serialize(&doc));
                out.push('\n');
                let _ = std::fs::write(&manifest_path, out.as_bytes());
            }
        }

        if std::env::var("APKTOOL_DEBUG").is_ok() { eprintln!("manifest: stage 4 (rewritten)"); }
        // Record feature flags.
        let xml = match std::fs::read_to_string(&manifest_path) {
            Ok(x) => x,
            Err(_) => return Ok(()),
        };
        for flag in xmltext::all_attr_values(&xml, "android:featureFlag") {
            if let Some(flag) = flag.strip_prefix('!') {
                self.info.feature_flags.push((flag.to_string(), false));
            } else {
                self.info.feature_flags.push((flag, true));
            }
        }
        Ok(())
    }

    fn pull_value_from(&self, rel: &str, tag: &str, key: &str) -> Option<String> {
        let path = self.out_dir.join(rel);
        let xml = std::fs::read_to_string(path).ok()?;
        let key = key.replace(&format!("@{}/", tag), "");
        xmltext::pull_value(&xml, tag, &key)
    }
}

fn fix_id(group_id: u8, id: u32) -> u32 {
    if pkg_of(id) == 0 && group_id != 0 {
        ((group_id as u32) << 24) | (id & 0x00FFFFFF)
    } else {
        id
    }
}

fn collect_refs_from_value(value: &ResValue, out: &mut Vec<u32>) {
    match value {
        ResValue::Ref { res_id, .. } => out.push(*res_id),
        ResValue::Bag(BagValue::Attr(a)) => {
            out.push(a.parent_id);
            for s in &a.symbols {
                out.push(s.key_id);
            }
        }
        ResValue::Bag(BagValue::Style(s)) => {
            out.push(s.parent_id);
            for (_, key, v) in &s.items {
                out.push(*key);
                collect_refs_from_value(v, out);
            }
        }
        ResValue::Bag(BagValue::Array(items)) => {
            for v in items {
                collect_refs_from_value(v, out);
            }
        }
        ResValue::Bag(BagValue::Plurals(items)) => {
            for (_, v) in items {
                collect_refs_from_value(v, out);
            }
        }
        _ => {}
    }
}

fn policy_names(flags: u32) -> String {
    const NAMES: [(u32, &str); 6] = [
        (1, "system"),
        (2, "vendor"),
        (4, "product"),
        (8, "signature"),
        (16, "odm"),
        (32, "actor"),
    ];
    let mut out = Vec::new();
    for (bit, name) in NAMES {
        if (flags & bit) != 0 {
            out.push(name);
        }
    }
    if out.is_empty() {
        return flags.to_string();
    }
    out.join("|")
}

/// ResOverlayable XML serialization in apktool emits policy names joined by '|'.
/// Port of the Java version's <overlayable> emission.
pub struct ManifestHandler {
    hide_sdk_info: bool,
    package_name: Option<String>,
    version_code: Option<i32>,
    version_name: Option<String>,
    min_sdk: Option<String>,
    target_sdk: Option<String>,
    max_sdk: Option<String>,
}

impl ManifestHandler {
    fn new() -> ManifestHandler {
        ManifestHandler {
            hide_sdk_info: false,
            package_name: None,
            version_code: None,
            version_name: None,
            min_sdk: None,
            target_sdk: None,
            max_sdk: None,
        }
    }
}

impl EventHandler for ManifestHandler {
    fn on_event(&mut self, event: &HandlerEvent) -> bool {
        match event {
            HandlerEvent::StartTag { name, attrs } => match *name {
                "manifest" => {
                    for (ns, n, value) in attrs {
                        if value.is_empty() {
                            continue;
                        }
                        if ns.is_empty() {
                            if n == "package" {
                                self.package_name = Some(value.clone());
                            }
                        } else if ns == crate::res::axml::ANDROID_RES_NS {
                            match n.as_str() {
                                "versionCode" => {
                                    self.version_code = value.parse::<i32>().ok();
                                }
                                "versionName" => {
                                    self.version_name = Some(value.clone());
                                }
                                _ => {}
                            }
                        }
                    }
                    false
                }
                "uses-sdk" => {
                    for (ns, n, value) in attrs {
                        if value.is_empty() {
                            continue;
                        }
                        if ns == crate::res::axml::ANDROID_RES_NS {
                            match n.as_str() {
                                "minSdkVersion" => self.min_sdk = Some(value.clone()),
                                "targetSdkVersion" => self.target_sdk = Some(value.clone()),
                                "maxSdkVersion" => self.max_sdk = Some(value.clone()),
                                _ => {}
                            }
                        }
                    }
                    self.hide_sdk_info
                }
                _ => false,
            },
            HandlerEvent::EndTag { name } => {
                if *name == "uses-sdk" && self.hide_sdk_info {
                    true
                } else {
                    false
                }
            }
        }
    }
}

/// Framework path resolution (Framework.getApkFile).
pub fn framework_apk_path(frame_path: Option<&str>, tag: Option<&str>) -> Option<PathBuf> {
    let dir = match frame_path {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => {
            let base = std::env::var("XDG_DATA_HOME")
                .ok()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                    PathBuf::from(home).join(".local/share")
                });
            base.join("apktool/framework")
        }
    };
    let tag_suffix = |t: Option<&str>| -> String {
        match t {
            Some(t) if !t.is_empty() => format!("-{}.apk", t),
            _ => ".apk".to_string(),
        }
    };
    let with_tag = dir.join(format!("1{}", tag_suffix(tag)));
    if with_tag.exists() {
        return Some(with_tag);
    }
    let untagged = dir.join(format!("1{}", tag_suffix(None)));
    if untagged.exists() {
        return Some(untagged);
    }
    if !dir.exists() {
        let _ = std::fs::create_dir_all(&dir);
    }
    // Extract the built-in framework shipped alongside this binary (framework/1.apk).
    let exe = std::env::current_exe().ok()?;
    let bundled = exe.parent()?.parent()?.join("framework/1.apk");
    if bundled.exists() {
        let dest = untagged;
        if std::fs::copy(&bundled, &dest).is_ok() {
            return Some(dest);
        }
    }
    // Fallback: reference copy of the framework in the project directory.
    let fallback = Path::new("/home/z/.local/share/apktool/framework/1.apk");
    if fallback.exists() {
        return Some(fallback.to_path_buf());
    }
    None
}
