use crate::fasthash::FastMap;
use crate::res::arsc::ArscParser;
use crate::res::axml::{AxmlDecoder, EventHandler};
use crate::res::serializer::ResXmlSerializer;
use crate::res::table::*;
use crate::res::values::*;
use crate::zip::ZipFile;
use std::collections::{BTreeSet, HashMap};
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
    pub uses_library: Vec<String>,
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
    pub feature_flags: BTreeSet<String>,
}
impl ApkInfoState {
    pub fn new() -> ApkInfoState {
        ApkInfoState {
            uses_framework_ids: Vec::new(),
            frame_tag: None,
            uses_library: Vec::new(),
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
            feature_flags: BTreeSet::new(),
        }
    }
}
enum FileTaskKind {
    Xml,
    Png9,
    Raw,
}
struct FileTask {
    path: String,
    out_path: PathBuf,
    kind: FileTaskKind,
}
pub struct ResDecoder<'a> {
    pub table: ResTable,
    pub zip: &'a ZipFile,
    pub out_dir: PathBuf,
    pub config: DecodeConfig,
    pub info: ApkInfoState,
    pub res_file_map: HashMap<String, String>,
    framework_loaded: bool,
    prefetched_framework: Option<Result<Vec<ResPackageGroup>, String>>,
    pub first_error: Option<String>,
    jobs: usize,
}
impl<'a> ResDecoder<'a> {
    pub fn new(
        zip: &'a ZipFile,
        out_dir: &Path,
        config: DecodeConfig,
        jobs: usize,
    ) -> ResDecoder<'a> {
        ResDecoder {
            table: ResTable::new(),
            zip,
            out_dir: out_dir.to_path_buf(),
            config,
            info: ApkInfoState::new(),
            res_file_map: HashMap::new(),
            framework_loaded: false,
            prefetched_framework: None,
            first_error: None,
            jobs: jobs.max(1),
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
        let flags = parser.flags();
        self.table = parser.table;
        self.info.sparse_entries = self.table.has_sparse;
        self.info.compact_entries = self.table.has_compact;
        if let Some(flags) = flags {
            self.info.feature_flags.extend(flags);
        }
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
    pub fn ensure_framework(&mut self) -> Result<(), String> {
        if self.framework_loaded {
            return Ok(());
        }
        if self.table.get_package_group_index(SYS_PACKAGE_ID).is_some() {
            self.framework_loaded = true;
            return Ok(());
        }
        if let Some(result) = self.prefetched_framework.take() {
            let groups = result?;
            return self.merge_framework_groups(groups);
        }
        let path = framework_apk_path(
            self.config.frame_path.as_deref(),
            self.config.frame_tag.as_deref(),
        );
        let path = match path {
            Some(p) => p,
            None => return Err("Framework not found".into()),
        };
        let groups = parse_framework_groups(&path)?;
        self.merge_framework_groups(groups)
    }
    fn merge_framework_groups(
        &mut self,
        groups: Vec<ResPackageGroup>,
    ) -> Result<(), String> {
        for g in groups {
            let gi = self.table.add_package_group(g.id, g.name.clone(), true)?;
            self.table.package_groups[gi] = g;
        }
        self.framework_loaded = true;
        if !self.table.frame_package_ids.contains(&SYS_PACKAGE_ID) {
            self.table.frame_package_ids.push(SYS_PACKAGE_ID);
        }
        Ok(())
    }
    fn scan_refs_and_load_framework(&mut self) -> Result<(), String> {
        let needs_framework = self
            .collect_value_refs()
            .iter()
            .any(|&id| pkg_of(id) == SYS_PACKAGE_ID);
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
    pub fn decode_resources(&mut self) -> Result<(), String> {
        let framework_candidate = if self.framework_loaded {
            None
        } else {
            existing_framework_apk_path(
                self.config.frame_path.as_deref(),
                self.config.frame_tag.as_deref(),
            )
        };
        let (load_result, framework_result) = std::thread::scope(|scope| {
            let handle = framework_candidate
                .map(|path| scope.spawn(move || parse_framework_groups(&path)));
            let load_result = self.load_table();
            let framework_result = handle.map(|h| match h.join() {
                Ok(result) => result,
                Err(_) => Err("Framework worker panicked".to_string()),
            });
            (load_result, framework_result)
        });
        if let Some(result) = framework_result {
            self.prefetched_framework = Some(result);
        }
        load_result?;
        self.scan_refs_and_load_framework()?;
        self.resolve_keys()?;
        self.decode_file_resources()?;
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
        let mut style_keys: Vec<(u32, u32)> = Vec::new();
        let mut symbol_keys: Vec<(u32, u32)> = Vec::new();
        {
            let group = &self.table.package_groups[gi];
            let mut scan_entry = |entry: &ResEntry| {
                if let ResValue::Bag(bag) = &entry.value {
                    match bag {
                        BagValue::Attr(a) => {
                            for s in &a.symbols {
                                symbol_keys.push((entry.res_id, s.key_id));
                            }
                        }
                        BagValue::Style(style) => {
                            for (_, key_id, _) in &style.items {
                                style_keys.push((entry.res_id, *key_id));
                            }
                        }
                        _ => {}
                    }
                }
            };
            if group_id == SYS_PACKAGE_ID {
                for pkg in &group.packages {
                    for entry in pkg.entries.values() {
                        scan_entry(entry);
                    }
                }
            } else {
                for entry in group.base().entries.values() {
                    scan_entry(entry);
                }
            }
        }
        for (_, key_id) in symbol_keys {
            let fixed = fix_id(group_id, key_id);
            if self.table.resolve_spec(fixed).is_some() {
                continue;
            }
            if skip_unresolved || pkg_of(key_id) != group_id {
                continue;
            }
            self.inject_dummy(key_id, "id", ResValue::CustomId);
        }
        for (_, key_id) in style_keys {
            let fixed = fix_id(group_id, key_id);
            if self.table.resolve_entry(fixed).is_some() {
                continue;
            }
            if skip_unresolved || pkg_of(key_id) != group_id {
                continue;
            }
            self.inject_dummy(
                key_id,
                "attr",
                ResValue::Bag(BagValue::Attr(AttrData::default_attr())),
            );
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
    fn apply_pending_attr_mutations(&mut self, pending: Vec<(u32, u8)>) {
        for (name_id, value_type) in pending {
            self.table.add_value_type_to_attr(name_id, value_type);
        }
    }
    fn decode_file_resources(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let group_id = self.table.package_groups[gi].id;
        let entries: Vec<(u32, String, EntryQualifiers, Option<EntryFlag>, String)> = {
            let group = &self.table.package_groups[gi];
            let app_pkg = group.base();
            let list: Vec<&ResEntry> = if group_id == SYS_PACKAGE_ID {
                group.list_entries()
            } else {
                app_pkg.list_entries()
            };
            list.into_iter()
                .filter_map(|e| {
                    let ResValue::FileRef { path } = &e.value else {
                        return None;
                    };
                    let type_name = group
                        .base()
                        .type_specs
                        .get(&e.type_id)
                        .map(|t| t.name.clone())
                        .unwrap_or_default();
                    Some((
                        e.res_id,
                        type_name,
                        e.qualifiers.clone(),
                        e.flag.clone(),
                        path.clone(),
                    ))
                })
                .collect()
        };
        let mut created_dirs: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
        let mut tasks: Vec<FileTask> = Vec::with_capacity(entries.len());
        for (res_id, type_name, qualifiers, flag, path) in entries {
            if !self.zip.contains(&path) {
                let pkg = self.table.package_groups[gi].base_mut();
                if let Some(entry) = pkg.get_entry_mut_by_key(res_id, &qualifiers, flag.as_ref()) {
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
            let mut kind = FileTaskKind::Raw;
            if !ext.is_empty() && type_name != "raw" {
                match ext.as_str() {
                    "xml" | "xsd" => kind = FileTaskKind::Xml,
                    "9.png" => kind = FileTaskKind::Png9,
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
                if ext.is_empty() {
                    String::new()
                } else {
                    format!(".{}", ext)
                }
            );
            self.res_file_map.insert(path.clone(), out_rel.clone());
            let out_path = self.out_dir.join(&out_rel);
            if let Some(parent) = out_path.parent() {
                if !created_dirs.contains(parent) {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    created_dirs.insert(parent.to_path_buf());
                }
            }
            tasks.push(FileTask {
                path,
                out_path,
                kind,
            });
        }
        if self.jobs <= 1 || tasks.len() <= 1 {
            for task in &tasks {
                self.decode_file_task_sequential(task)?;
            }
            return Ok(());
        }
        let table = &self.table;
        let zip = self.zip;
        let ignore_raw_values = self.config.ignore_raw_values;
        let skip_unresolved = self.config.is_decode_resolve_lazy();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let total = tasks.len();
        let worker = || -> (bool, Vec<String>) {
            let mut conflict = false;
            let mut feature_flags = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= total {
                    break;
                }
                let task = &tasks[i];
                let data = match zip.read(&task.path) {
                    Ok(data) => data,
                    Err(_) => continue,
                };
                match task.kind {
                    FileTaskKind::Xml => {
                        let mut serial = ResXmlSerializer::new(true);
                        let mut handler = ResXmlHandler::new();
                        let (result, task_conflict) = {
                            let mut dec = AxmlDecoder::new_readonly(
                                table,
                                ignore_raw_values,
                                skip_unresolved,
                            );
                            let result = dec.decode(&data, &mut serial, Some(&mut handler));
                            (result, dec.has_conflict())
                        };
                        if task_conflict {
                            conflict = true;
                        }
                        match result {
                            Ok(_) => {
                                feature_flags.extend(handler.feature_flags);
                                let _ = std::fs::write(&task.out_path, serial.result().as_bytes());
                            }
                            Err(_) => {
                                let _ = std::fs::write(&task.out_path, &data);
                            }
                        }
                    }
                    FileTaskKind::Png9 => match crate::res::ninepatch::decode_nine_patch(&data) {
                        Some(png_data) => {
                            let _ = std::fs::write(&task.out_path, &png_data);
                        }
                        None => {
                            let _ = std::fs::write(&task.out_path, &data);
                        }
                    },
                    FileTaskKind::Raw => {
                        let _ = std::fs::write(&task.out_path, &data);
                    }
                }
            }
            (conflict, feature_flags)
        };
        let results = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 1..self.jobs {
                let worker = &worker;
                handles.push(scope.spawn(move || worker()));
            }
            let mut out = vec![worker()];
            for handle in handles {
                if let Ok(result) = handle.join() {
                    out.push(result);
                }
            }
            out
        });
        let mut conflict = false;
        for (task_conflict, feature_flags) in results {
            conflict |= task_conflict;
            self.info.feature_flags.extend(feature_flags);
        }
        if conflict {
            for task in &tasks {
                if matches!(task.kind, FileTaskKind::Xml) {
                    self.decode_file_task_sequential(task)?;
                }
            }
        }
        Ok(())
    }
    fn decode_file_task_sequential(&mut self, task: &FileTask) -> Result<(), String> {
        let data = match self.zip.read(&task.path) {
            Ok(data) => data,
            Err(_) => return Ok(()),
        };
        match task.kind {
            FileTaskKind::Xml => {
                let mut serial = ResXmlSerializer::new(true);
                let mut handler = ResXmlHandler::new();
                let ignore_raw_values = self.config.ignore_raw_values;
                let skip_unresolved = self.config.is_decode_resolve_lazy();
                let (result, pending) = {
                    let mut dec = AxmlDecoder::new(&mut self.table, ignore_raw_values, skip_unresolved);
                    let result = dec.decode(&data, &mut serial, Some(&mut handler));
                    (result, dec.take_pending_mutations())
                };
                self.apply_pending_attr_mutations(pending);
                match result {
                    Ok(_) => {
                        self.info
                            .feature_flags
                            .extend(handler.feature_flags.iter().cloned());
                        let _ = std::fs::write(&task.out_path, serial.result().as_bytes());
                    }
                    Err(_) => {
                        let _ = std::fs::write(&task.out_path, &data);
                    }
                }
            }
            FileTaskKind::Png9 => match crate::res::ninepatch::decode_nine_patch(&data) {
                Some(png_data) => {
                    let _ = std::fs::write(&task.out_path, &png_data);
                }
                None => {
                    let _ = std::fs::write(&task.out_path, &data);
                }
            },
            FileTaskKind::Raw => {
                let _ = std::fs::write(&task.out_path, &data);
            }
        }
        Ok(())
    }
    fn generate_values_xmls(&mut self) -> Result<(), String> {
        let gi = match self.table.main_group {
            Some(gi) => gi,
            None => return Ok(()),
        };
        let table = &self.table;
        let out_dir = self.out_dir.as_path();
        let group_id = table.package_groups[gi].id;
        let group = &table.package_groups[gi];
        let app_pkg = group.base();
        struct ValueEntry<'a> {
            res_id: u32,
            name: &'a str,
            value: &'a ResValue,
            feature_flag: Option<(&'a str, bool)>,
        }
        struct ValueGroup<'a> {
            type_name: &'a str,
            qualifiers: &'a str,
            has_namespace: bool,
            entries: Vec<ValueEntry<'a>>,
        }
        let mut type_names: Vec<&str> = vec![""; 256];
        for (type_id, spec) in &app_pkg.type_specs {
            type_names[*type_id as usize] = spec.name.as_str();
        }
        let mut groups: FastMap<u64, ValueGroup<'_>> = FastMap::default();
        fn add_entry<'a>(
            groups: &mut FastMap<u64, ValueGroup<'a>>,
            table: &'a ResTable,
            app_pkg: &'a ResPackage,
            type_names: &[&'a str],
            entry: &'a ResEntry,
            use_package_specs: bool,
        ) {
            if matches!(&entry.value, ResValue::FileRef { .. }) {
                return;
            }
            if !app_pkg.aliases.is_empty() && app_pkg.aliases.contains_key(&entry.res_id) {
                return;
            }
            let type_name = type_names[entry.type_id as usize];
            let spec = if use_package_specs {
                app_pkg.entry_specs.get(&entry.res_id)
            } else {
                table.resolve_spec(entry.res_id)
            };
            let Some(spec) = spec else {
                return;
            };
            let feature_flag = entry
                .flag
                .as_ref()
                .map(|(flag_name, negated)| (&**flag_name, *negated));
            let group_key = ((entry.type_id as u64) << 32) | entry.qualifier_id as u64;
            let group = groups
                .entry(group_key)
                .or_insert_with(|| ValueGroup {
                    type_name,
                    qualifiers: &*entry.qualifiers,
                    has_namespace: false,
                    entries: Vec::new(),
                });
            if feature_flag.is_some() {
                group.has_namespace = true;
            }
            group.entries.push(ValueEntry {
                res_id: entry.res_id,
                name: spec.name.as_str(),
                value: &entry.value,
                feature_flag,
            });
        }
        if group_id == SYS_PACKAGE_ID {
            for pkg in &group.packages {
                for entry in pkg.entries.values() {
                    add_entry(&mut groups, table, app_pkg, &type_names, entry, false);
                }
            }
        } else {
            for entry in app_pkg.entries.values() {
                add_entry(&mut groups, table, app_pkg, &type_names, entry, true);
            }
        }
        let mut keys: Vec<u64> = groups.keys().copied().collect();
        keys.sort_unstable();
        let mut work: Vec<ValueGroup<'_>> = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(group) = groups.remove(&key) {
                work.push(group);
            }
        }
        let sort_chunk = |chunk: &mut [ValueGroup<'_>]| {
            for group in chunk {
                group.entries.sort_by_key(|e| e.res_id);
            }
        };
        if self.jobs > 1 && work.len() > 1 {
            let chunk = work.len().div_ceil(self.jobs);
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for part in work.chunks_mut(chunk) {
                    handles.push(scope.spawn(move || sort_chunk(part)));
                }
                for h in handles {
                    let _ = h.join();
                }
            });
        } else {
            sort_chunk(&mut work);
        }
        let write_group = |group: &ValueGroup<'_>| {
            let file_stem = if group.type_name.ends_with('s') {
                group.type_name.to_string()
            } else if group.type_name == "^attr-private" {
                "attrs-private".to_string()
            } else {
                format!("{}s", group.type_name)
            };
            let out_rel = format!("res/values{}/{}.xml", group.qualifiers, file_stem);
            let out_path = out_dir.join(&out_rel);
            if let Some(parent) = out_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut serial = ResXmlSerializer::new(false);
            serial.set_output();
            serial.start_document();
            if group.has_namespace {
                serial.set_prefix("android", crate::res::axml::ANDROID_RES_NS);
            }
            serial.start_tag(None, "resources");
            for entry in &group.entries {
                let ctx = EntryCtx {
                    type_name: group.type_name,
                    entry_name: entry.name,
                    res_id: entry.res_id,
                    feature_flag: entry.feature_flag,
                };
                match entry.value {
                    ResValue::Bag(bag) => bag.serialize_to_values_xml(&mut serial, table, &ctx),
                    other => other.serialize_to_values_xml(&mut serial, table, &ctx),
                }
            }
            serial.end_tag(None, "resources");
            serial.end_document();
            let _ = std::fs::write(&out_path, serial.result().as_bytes());
        };
        if self.jobs <= 1 || work.len() <= 1 {
            for group in &work {
                write_group(group);
            }
            return Ok(());
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let total = work.len();
        let worker = || loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if i >= total {
                break;
            }
            write_group(&work[i]);
        };
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 1..self.jobs {
                handles.push(scope.spawn(worker));
            }
            worker();
            for h in handles {
                let _ = h.join();
            }
        });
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
        specs.sort_by_key(|(res_id, ..)| *res_id);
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
        let group = &self.table.package_groups[gi];
        let mut sub_specs: Vec<(u32, u8, u16, String, String)> = Vec::new();
        for pkg in group.packages.iter().skip(1) {
            for spec in pkg.list_entry_specs() {
                let type_name = pkg
                    .type_specs
                    .get(&spec.type_id)
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                sub_specs.push((
                    spec.res_id,
                    spec.type_id,
                    spec.id as u16,
                    spec.name.clone(),
                    type_name,
                ));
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
            let target = if is_alias {
                &mut final_groups
            } else {
                &mut staging_groups
            };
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
            self.write_staging_xml(
                "res/values/public-staging.xml",
                "staging-public-group",
                &staging_groups,
            )?;
        }
        if !final_groups.is_empty() {
            self.write_staging_xml(
                "res/values/public-final.xml",
                "staging-public-group-final",
                &final_groups,
            )?;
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
        let Some(gi) = self.table.main_group else {
            return Ok(());
        };
        let pkg_id = self.table.package_groups[gi].id;
        let mut serial = ResXmlSerializer::new(false);
        serial.set_output();
        serial.start_document();
        serial.start_tag(None, "resources");
        for (type_id, type_name, entries) in groups {
            serial.start_tag(None, group_tag);
            serial.attribute(None, "type", type_name);
            serial.attribute(
                None,
                "first-id",
                &format!("0x{:08x}", res_id_of(pkg_id, *type_id, 0)),
            );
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
                        serial.attribute(
                            None,
                            "type",
                            &self
                                .table
                                .resolve_spec_type_name(*res_id)
                                .unwrap_or_default(),
                        );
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
    pub fn decode_manifest(&mut self) -> Result<(), String> {
        let data = self
            .zip
            .read("AndroidManifest.xml")
            .map_err(|e| format!("Could not read AndroidManifest.xml: {}", e))?;
        let refs = crate::res::axml_scan::scan_refs(&data);
        if refs.iter().any(|&id| pkg_of(id) == SYS_PACKAGE_ID) {
            self.ensure_framework()?;
        }
        let mut handler = ManifestHandler::new(self.config.analysis_mode);
        let mut serial = ResXmlSerializer::new(true);
        let ignore_raw_values = self.config.ignore_raw_values;
        let skip_unresolved = self.config.is_decode_resolve_lazy();
        let (result, pending) = {
            let mut dec = AxmlDecoder::new(&mut self.table, ignore_raw_values, skip_unresolved);
            let result = dec.decode(&data, &mut serial, Some(&mut handler));
            (result, dec.take_pending_mutations())
        };
        self.apply_pending_attr_mutations(pending);
        let result = result?;
        let manifest_path = self.out_dir.join("AndroidManifest.xml");
        let _ = std::fs::write(&manifest_path, serial.result().as_bytes());
        if result.has_raw_values && !self.config.ignore_raw_values {
            self.info.keep_raw_values = true;
        }
        self.info
            .feature_flags
            .extend(handler.feature_flags.iter().cloned());
        self.info.version_code = handler.version_code;
        self.info.version_name = handler.version_name;
        self.info.min_sdk_version = handler.min_sdk;
        self.info.target_sdk_version = handler.target_sdk;
        self.info.max_sdk_version = handler.max_sdk;
        self.info.package_name = handler.package_name.clone();
        if let Some(gi) = self.table.main_group {
            let group = &self.table.package_groups[gi];
            self.info.package_id = Some(group.id);
            let resources_package = group.name.clone();
            let manifest_package = self.info.package_name.take();
            if manifest_package.as_deref() != Some(resources_package.as_str()) {
                self.info.package_name = Some(resources_package);
            } else {
                self.info.package_name = None;
            }
            let min = self.info.min_sdk_version.clone();
            if let Some(v) = min {
                if let Some(resolved) =
                    self.pull_value_from("res/values/integers.xml", "integer", &v)
                {
                    self.info.min_sdk_version = Some(resolved);
                }
            }
            let target = self.info.target_sdk_version.clone();
            if let Some(v) = target {
                if let Some(resolved) =
                    self.pull_value_from("res/values/integers.xml", "integer", &v)
                {
                    self.info.target_sdk_version = Some(resolved);
                }
            }
            let max = self.info.max_sdk_version.clone();
            if let Some(v) = max {
                if let Some(resolved) =
                    self.pull_value_from("res/values/integers.xml", "integer", &v)
                {
                    self.info.max_sdk_version = Some(resolved);
                }
            }
            let version_name = self.info.version_name.clone();
            if let Some(vn) = version_name {
                if let Some(resolved) =
                    self.pull_value_from("res/values/strings.xml", "string", &vn)
                {
                    self.info.version_name = Some(resolved);
                }
            }
            let mut frame_ids = self.table.frame_package_ids.clone();
            if !frame_ids.is_empty() {
                frame_ids.sort();
                self.info.uses_framework_ids = frame_ids;
                self.info.frame_tag = self.config.frame_tag.clone();
            }
            let mut lib_ids = self.table.lib_package_ids.clone();
            if !lib_ids.is_empty() {
                lib_ids.sort();
                for id in lib_ids {
                    let name = if id == group.id {
                        group.name.clone()
                    } else {
                        self.table
                            .dynamic_ref_table
                            .iter()
                            .find(|(i, _)| *i == id)
                            .map(|(_, n)| n.clone())
                            .unwrap_or_default()
                    };
                    self.info.uses_library.push(name);
                }
            }
        } else {
            self.info.package_name = None;
        }
        Ok(())
    }
    fn pull_value_from(&self, rel: &str, tag: &str, key: &str) -> Option<String> {
        let path = self.out_dir.join(rel);
        let xml = std::fs::read_to_string(path).ok()?;
        if key.is_empty() || !key.starts_with('@') {
            return None;
        }
        let rest = &key[1..];
        let slash = rest.find('/')?;
        if &rest[..slash] != tag {
            return None;
        }
        let name = &rest[slash + 1..];
        crate::res::xmltext::pull_value(&xml, tag, name)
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
pub struct ResXmlHandler {
    pub feature_flags: BTreeSet<String>,
}
impl ResXmlHandler {
    pub fn new() -> ResXmlHandler {
        ResXmlHandler {
            feature_flags: BTreeSet::new(),
        }
    }
}
impl EventHandler for ResXmlHandler {
    fn on_attribute(
        &mut self,
        _depth: usize,
        _tag: &str,
        ns: &str,
        name: &str,
        value: &str,
    ) -> bool {
        record_feature_flag(&mut self.feature_flags, ns, name, value);
        false
    }
}
fn record_feature_flag(flags: &mut BTreeSet<String>, ns: &str, name: &str, value: &str) {
    if ns == crate::res::axml::ANDROID_RES_NS && name == "featureFlag" && !value.is_empty() {
        let flag = if let Some(rest) = value.strip_prefix('!') {
            if rest.is_empty() {
                return;
            }
            rest
        } else {
            value
        };
        flags.insert(flag.to_string());
    }
}
pub struct ManifestHandler {
    analysis_mode: bool,
    pub feature_flags: BTreeSet<String>,
    pub package_name: Option<String>,
    pub version_code: Option<i32>,
    pub version_name: Option<String>,
    pub min_sdk: Option<String>,
    pub target_sdk: Option<String>,
    pub max_sdk: Option<String>,
}
impl ManifestHandler {
    fn new(analysis_mode: bool) -> ManifestHandler {
        ManifestHandler {
            analysis_mode,
            feature_flags: BTreeSet::new(),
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
    fn on_start_tag(
        &mut self,
        depth: usize,
        name: &str,
        attrs: &[(String, String, String)],
    ) -> bool {
        if depth == 2 && name == "uses-sdk" {
            for (ns, n, value) in attrs {
                if ns == crate::res::axml::ANDROID_RES_NS {
                    match n.as_str() {
                        "minSdkVersion" => self.min_sdk = Some(value.clone()),
                        "targetSdkVersion" => self.target_sdk = Some(value.clone()),
                        "maxSdkVersion" => self.max_sdk = Some(value.clone()),
                        _ => {}
                    }
                }
            }
            if !self.analysis_mode {
                return true;
            }
        }
        false
    }
    fn on_attribute(&mut self, depth: usize, tag: &str, ns: &str, name: &str, value: &str) -> bool {
        if depth == 1 && tag == "manifest" {
            if ns.is_empty() {
                if name == "package" {
                    self.package_name = Some(value.to_string());
                }
            } else if ns == crate::res::axml::ANDROID_RES_NS {
                if name == "versionCode" {
                    self.version_code = value.parse::<i32>().ok();
                    if !self.analysis_mode {
                        return true;
                    }
                } else if name == "versionName" {
                    self.version_name = Some(value.to_string());
                    if !self.analysis_mode {
                        return true;
                    }
                }
            }
        }
        record_feature_flag(&mut self.feature_flags, ns, name, value);
        false
    }
    fn on_end_tag(&mut self, depth: usize, name: &str) -> bool {
        if depth == 2 && name == "uses-sdk" && !self.analysis_mode {
            return true;
        }
        false
    }
}
fn framework_dir(frame_path: Option<&str>) -> PathBuf {
    match frame_path {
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
    }
}
fn framework_tag_suffix(tag: Option<&str>) -> String {
    match tag {
        Some(t) if !t.is_empty() => format!("-{}.apk", t),
        _ => ".apk".to_string(),
    }
}
fn framework_apk_path_if_exists(frame_path: Option<&str>, tag: Option<&str>) -> Option<PathBuf> {
    let dir = framework_dir(frame_path);
    let with_tag = dir.join(format!("1{}", framework_tag_suffix(tag)));
    if with_tag.exists() {
        return Some(with_tag);
    }
    let untagged = dir.join(format!("1{}", framework_tag_suffix(None)));
    if untagged.exists() {
        return Some(untagged);
    }
    None
}
fn existing_framework_apk_path(frame_path: Option<&str>, tag: Option<&str>) -> Option<PathBuf> {
    framework_apk_path_if_exists(frame_path, tag)
}
fn parse_framework_groups(path: &Path) -> Result<Vec<ResPackageGroup>, String> {
    let fw_zip = ZipFile::open(path)
        .map_err(|e| format!("Could not open framework: {} ({})", e, path.display()))?;
    let arsc = fw_zip
        .read("resources.arsc")
        .map_err(|e| format!("Framework has no resources.arsc: {}", e))?;
    let mut parser = ArscParser::new(true, true);
    parser.parse(&arsc)?;
    Ok(parser.table.package_groups)
}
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
    let exe = std::env::current_exe().ok()?;
    let bundled = exe.parent()?.parent()?.join("framework/1.apk");
    if bundled.exists() {
        let dest = untagged;
        if std::fs::copy(&bundled, &dest).is_ok() {
            return Some(dest);
        }
    }
    None
}
