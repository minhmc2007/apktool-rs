use crate::fasthash::{FastMap, FastSet};
use crate::res::stringpool::Text;
use crate::res::values::{AttrKind, ResValue, Symbol};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
pub type EntryQualifiers = Arc<str>;
pub type EntryFlag = (Arc<str>, bool);
pub fn res_id_of(pkg: u8, type_id: u8, entry: u32) -> u32 {
    ((pkg as u32) << 24) | ((type_id as u32) << 16) | (entry & 0xFFFF)
}
pub fn pkg_of(id: u32) -> u8 {
    ((id >> 24) & 0xFF) as u8
}
pub fn type_of(id: u32) -> u8 {
    ((id >> 16) & 0xFF) as u8
}
pub fn entry_of(id: u32) -> u32 {
    id & 0xFFFF
}
pub const SYS_PACKAGE_ID: u8 = 0x01;
pub const APP_PACKAGE_ID: u8 = 0x7F;
#[derive(Debug, Clone)]
pub struct ResConfig {
    pub mcc: u32,
    pub mnc: u32,
    pub language: String,
    pub region: String,
    pub orientation: u32,
    pub touchscreen: u32,
    pub density: u32,
    pub keyboard: u32,
    pub navigation: u32,
    pub input_flags: u32,
    pub grammatical_inflection: u32,
    pub screen_width: u32,
    pub screen_height: u32,
    pub sdk_version: u32,
    pub minor_version: u32,
    pub screen_layout: u32,
    pub ui_mode: u32,
    pub smallest_screen_width_dp: u32,
    pub screen_width_dp: u32,
    pub screen_height_dp: u32,
    pub locale_script: String,
    pub locale_variant: String,
    pub screen_layout2: u32,
    pub color_mode: u32,
    pub unknown: Option<Vec<u8>>,
    pub qualifiers: String,
    pub is_invalid: bool,
}
impl ResConfig {
    pub fn default_config() -> ResConfig {
        ResConfig {
            mcc: 0,
            mnc: 0,
            language: String::new(),
            region: String::new(),
            orientation: 0,
            touchscreen: 0,
            density: 0,
            keyboard: 0,
            navigation: 0,
            input_flags: 0,
            grammatical_inflection: 0,
            screen_width: 0,
            screen_height: 0,
            sdk_version: 0,
            minor_version: 0,
            screen_layout: 0,
            ui_mode: 0,
            smallest_screen_width_dp: 0,
            screen_width_dp: 0,
            screen_height_dp: 0,
            locale_script: String::new(),
            locale_variant: String::new(),
            screen_layout2: 0,
            color_mode: 0,
            unknown: None,
            qualifiers: String::new(),
            is_invalid: false,
        }
    }
    pub fn compute_qualifiers(&self) -> (String, bool) {
        let mut sb = String::new();
        let mut invalid = false;
        if self.mcc != 0 {
            sb.push_str(&format!("-mcc{:03}", self.mcc));
        }
        if self.mnc != 0 {
            let v = if self.mnc == 0xFFFF { 0 } else { self.mnc };
            sb.push_str(&format!("-mnc{:02}", v));
        }
        if !self.language.is_empty() {
            if self.locale_script.is_empty()
                && (self.region.is_empty() || self.region.chars().count() == 2)
                && self.locale_variant.is_empty()
            {
                sb.push('-');
                sb.push_str(&self.language);
                if !self.region.is_empty() {
                    sb.push_str("-r");
                    sb.push_str(&self.region);
                }
            } else {
                sb.push_str("-b+");
                sb.push_str(&self.language);
                if !self.locale_script.is_empty() {
                    sb.push('+');
                    sb.push_str(&self.locale_script);
                }
                if !self.region.is_empty() {
                    sb.push('+');
                    sb.push_str(&self.region);
                }
                if !self.locale_variant.is_empty() {
                    sb.push('+');
                    sb.push_str(&self.locale_variant);
                }
            }
        }
        match self.grammatical_inflection & 0x03 {
            0 => {}
            1 => sb.push_str("-neuter"),
            2 => sb.push_str("-feminine"),
            3 => sb.push_str("-masculine"),
            _ => {
                sb.push_str(&format!(
                    "-grammaticalGender={}",
                    self.grammatical_inflection & 0x03
                ));
                invalid = true;
            }
        }
        match self.screen_layout & 0xC0 {
            0x00 => {}
            0x40 => sb.push_str("-ldltr"),
            0x80 => sb.push_str("-ldrtl"),
            _ => {
                sb.push_str(&format!("-layoutDir={}", self.screen_layout & 0xC0));
                invalid = true;
            }
        }
        if self.smallest_screen_width_dp != 0 {
            sb.push_str(&format!("-sw{}dp", self.smallest_screen_width_dp));
        }
        if self.screen_width_dp != 0 {
            sb.push_str(&format!("-w{}dp", self.screen_width_dp));
        }
        if self.screen_height_dp != 0 {
            sb.push_str(&format!("-h{}dp", self.screen_height_dp));
        }
        match self.screen_layout & 0x0F {
            0 => {}
            1 => sb.push_str("-small"),
            2 => sb.push_str("-normal"),
            3 => sb.push_str("-large"),
            4 => sb.push_str("-xlarge"),
            _ => {
                sb.push_str(&format!("-screenSize={}", self.screen_layout & 0x0F));
                invalid = true;
            }
        }
        match self.screen_layout & 0x30 {
            0x00 => {}
            0x10 => sb.push_str("-notlong"),
            0x20 => sb.push_str("-long"),
            _ => {
                sb.push_str(&format!("-screenLong={}", self.screen_layout & 0x30));
                invalid = true;
            }
        }
        match self.screen_layout2 & 0x03 {
            0 => {}
            1 => sb.push_str("-notround"),
            2 => sb.push_str("-round"),
            _ => {
                sb.push_str(&format!("-screenRound={}", self.screen_layout2 & 0x03));
                invalid = true;
            }
        }
        match self.color_mode & 0x03 {
            0 => {}
            1 => sb.push_str("-nowidecg"),
            2 => sb.push_str("-widecg"),
            _ => {
                sb.push_str(&format!("-colorModeWideCG={}", self.color_mode & 0x03));
                invalid = true;
            }
        }
        match self.color_mode & 0x0C {
            0x00 => {}
            0x04 => sb.push_str("-lowdr"),
            0x08 => sb.push_str("-highdr"),
            _ => {
                sb.push_str(&format!("-colorModeHdr={}", self.color_mode & 0x0C));
                invalid = true;
            }
        }
        match self.orientation {
            0 => {}
            1 => sb.push_str("-port"),
            2 => sb.push_str("-land"),
            3 => sb.push_str("-square"),
            _ => {
                sb.push_str(&format!("-orientation={}", self.orientation));
                invalid = true;
            }
        }
        match self.ui_mode & 0x0F {
            0 | 1 => {}
            2 => sb.push_str("-desk"),
            3 => sb.push_str("-car"),
            4 => sb.push_str("-television"),
            5 => sb.push_str("-appliance"),
            6 => sb.push_str("-watch"),
            7 => sb.push_str("-vrheadset"),
            0x0B => sb.push_str("-godzillaui"),
            0x0C => sb.push_str("-smallui"),
            0x0D => sb.push_str("-mediumui"),
            0x0E => sb.push_str("-largeui"),
            0x0F => sb.push_str("-hugeui"),
            _ => {
                sb.push_str(&format!("-uiModeType={}", self.ui_mode & 0x0F));
                invalid = true;
            }
        }
        match self.ui_mode & 0x30 {
            0x00 => {}
            0x10 => sb.push_str("-notnight"),
            0x20 => sb.push_str("-night"),
            _ => {
                sb.push_str(&format!("-uiModeNight={}", self.ui_mode & 0x30));
                invalid = true;
            }
        }
        match self.density {
            0 => {}
            120 => sb.push_str("-ldpi"),
            160 => sb.push_str("-mdpi"),
            213 => sb.push_str("-tvdpi"),
            240 => sb.push_str("-hdpi"),
            320 => sb.push_str("-xhdpi"),
            480 => sb.push_str("-xxhdpi"),
            640 => sb.push_str("-xxxhdpi"),
            0xFFFE => sb.push_str("-anydpi"),
            0xFFFF => sb.push_str("-nodpi"),
            v => sb.push_str(&format!("-{}dpi", v)),
        }
        match self.touchscreen {
            0 => {}
            1 => sb.push_str("-notouch"),
            2 => sb.push_str("-stylus"),
            3 => sb.push_str("-finger"),
            _ => {
                sb.push_str(&format!("-touchscreen={}", self.touchscreen));
                invalid = true;
            }
        }
        match self.input_flags & 0x03 {
            0 => {}
            1 => sb.push_str("-keysexposed"),
            2 => sb.push_str("-keyshidden"),
            3 => sb.push_str("-keyssoft"),
            _ => {
                sb.push_str(&format!("-keysHidden={}", self.input_flags & 0x03));
                invalid = true;
            }
        }
        match self.keyboard {
            0 => {}
            1 => sb.push_str("-nokeys"),
            2 => sb.push_str("-qwerty"),
            3 => sb.push_str("-12key"),
            _ => {
                sb.push_str(&format!("-keyboard={}", self.keyboard));
                invalid = true;
            }
        }
        match self.input_flags & 0x0C {
            0x00 => {}
            0x04 => sb.push_str("-navexposed"),
            0x08 => sb.push_str("-navhidden"),
            _ => {
                sb.push_str(&format!("-navHidden={}", self.input_flags & 0x0C));
                invalid = true;
            }
        }
        match self.navigation {
            0 => {}
            1 => sb.push_str("-nonav"),
            2 => sb.push_str("-dpad"),
            3 => sb.push_str("-trackball"),
            4 => sb.push_str("-wheel"),
            _ => {
                sb.push_str(&format!("-navigation={}", self.navigation));
                invalid = true;
            }
        }
        if self.screen_width != 0 && self.screen_height != 0 {
            sb.push_str(&format!("-{}x{}", self.screen_width, self.screen_height));
        }
        if self.sdk_version != 0 {
            sb.push_str(&format!("-v{}", self.sdk_version));
        }
        if let Some(unknown) = &self.unknown {
            let mut h: i32 = 1;
            for b in unknown {
                h = 31i32.wrapping_mul(h).wrapping_add(*b as i8 as i32);
            }
            sb.push_str(&format!("-unk{:08X}", h));
            invalid = true;
        }
        (sb, invalid)
    }
}
#[derive(Debug, Clone)]
pub struct ResTypeSpec {
    pub type_id: u8,
    pub name: String,
}
impl ResTypeSpec {
    pub fn is_bag_type(&self) -> bool {
        matches!(
            self.name.as_str(),
            "array" | "attr" | "^attr-private" | "plurals" | "style"
        )
    }
    pub fn is_value_type_name(&self) -> bool {
        is_valid_type_name(&self.name)
    }
}
#[derive(Debug, Clone)]
pub struct ResEntrySpec {
    pub res_id: u32,
    pub type_id: u8,
    pub id: u32,
    pub name: String,
}
pub const DUMMY_PREFIX: &str = "APKTOOL_DUMMY_";
pub const RENAMED_PREFIX: &str = "APKTOOL_RENAMED_";
fn is_valid_type_name(name: &str) -> bool {
    matches!(
        name,
        "anim"
            | "animator"
            | "array"
            | "attr"
            | "^attr-private"
            | "bool"
            | "color"
            | "dimen"
            | "drawable"
            | "font"
            | "fraction"
            | "id"
            | "integer"
            | "interpolator"
            | "layout"
            | "menu"
            | "mipmap"
            | "navigation"
            | "plurals"
            | "raw"
            | "string"
            | "style"
            | "transition"
            | "xml"
    )
}
fn is_valid_entry_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first = match chars.next() {
        Some(c) => c,
        None => return false,
    };
    if !(first.is_alphabetic() || first == '_' || first == '$') {
        return false;
    }
    for ch in chars {
        if !(ch.is_alphanumeric() || ch == '_' || ch == '$' || ch == '.' || ch == '-') {
            return false;
        }
    }
    true
}
#[derive(Debug, Clone)]
pub struct ResEntry {
    pub res_id: u32,
    pub type_id: u8,
    pub id: u32,
    pub qualifier_id: u32,
    pub qualifiers: EntryQualifiers,
    pub value: ResValue,
    pub flag: Option<EntryFlag>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntryKey {
    pub res_id: u32,
    pub qualifiers: u32,
    pub flag: Option<u32>,
}
pub struct ResPackage {
    pub group_index: usize,
    pub index: usize,
    pub type_specs: BTreeMap<u8, ResTypeSpec>,
    pub types: FastSet<(u8, EntryQualifiers)>,
    pub entry_specs: FastMap<u32, ResEntrySpec>,
    pub entry_spec_order: Vec<u32>,
    pub synthesized: FastSet<u32>,
    pub entries: FastMap<EntryKey, ResEntry>,
    qualifier_ids: FastMap<EntryQualifiers, u32>,
    qualifier_values: Vec<EntryQualifiers>,
    flag_ids: FastMap<EntryFlag, u32>,
    flag_values: Vec<EntryFlag>,
    pub name_registry: FastSet<String>,
    pub aliases: FastMap<u32, u32>,
    pub overlayables: Vec<ResOverlayable>,
    pub overlayable_names: HashMap<String, usize>,
}
impl ResPackage {
    pub fn new(group_index: usize, index: usize) -> ResPackage {
        ResPackage {
            group_index,
            index,
            type_specs: BTreeMap::new(),
            types: FastSet::default(),
            entry_specs: FastMap::default(),
            entry_spec_order: Vec::new(),
            synthesized: FastSet::default(),
            entries: FastMap::default(),
            qualifier_ids: FastMap::default(),
            qualifier_values: Vec::new(),
            flag_ids: FastMap::default(),
            flag_values: Vec::new(),
            name_registry: FastSet::default(),
            aliases: FastMap::default(),
            overlayables: Vec::new(),
            overlayable_names: HashMap::new(),
        }
    }
    pub(crate) fn resolve_alias(&self, res_id: u32) -> u32 {
        if self.aliases.is_empty() {
            return res_id;
        }
        *self.aliases.get(&res_id).unwrap_or(&res_id)
    }
    pub(crate) fn intern_qualifier(&mut self, qualifiers: &EntryQualifiers) -> u32 {
        if let Some(&id) = self.qualifier_ids.get(qualifiers) {
            return id;
        }
        let id = self.qualifier_values.len() as u32;
        self.qualifier_values.push(qualifiers.clone());
        self.qualifier_ids.insert(qualifiers.clone(), id);
        id
    }
    fn qualifier_id(&self, qualifiers: &str) -> Option<u32> {
        self.qualifier_ids.get(qualifiers).copied()
    }
    pub(crate) fn intern_flag(&mut self, flag: &EntryFlag) -> u32 {
        if let Some(&id) = self.flag_ids.get(flag) {
            return id;
        }
        let id = self.flag_values.len() as u32;
        self.flag_values.push(flag.clone());
        self.flag_ids.insert(flag.clone(), id);
        id
    }
    pub fn add_type(&mut self, type_id: u8, qualifiers: &str) {
        self.types.insert((type_id, Arc::from(qualifiers)));
    }
    pub(crate) fn add_type_shared(&mut self, type_id: u8, qualifiers: EntryQualifiers) {
        self.types.insert((type_id, qualifiers));
    }
    pub fn has_type_spec(&self, type_id: u8) -> bool {
        self.type_specs.contains_key(&type_id)
    }
    pub fn add_type_spec(&mut self, type_id: u8, type_name: &str) -> Result<(), String> {
        if self.type_specs.contains_key(&type_id) {
            return Err(format!(
                "Repeated type spec: typeId=0x{:02x}, typeName={}",
                type_id, type_name
            ));
        }
        let name = if is_valid_type_name(type_name) {
            type_name.to_string()
        } else {
            format!("invalid{:02X}", type_id)
        };
        self.type_specs
            .insert(type_id, ResTypeSpec { type_id, name });
        Ok(())
    }
    pub fn add_entry_spec(
        &mut self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        name: &str,
    ) -> Result<(), String> {
        let res_id = self.resolve_alias(res_id_of(group_id, type_id, entry_id));
        if self.entry_specs.contains_key(&res_id) {
            return Err(format!("Repeated entry spec: resId=0x{:08x}", res_id));
        }
        self.add_entry_spec_resolved(res_id, name)
    }
    pub(crate) fn add_entry_spec_resolved(
        &mut self,
        res_id: u32,
        name: &str,
    ) -> Result<(), String> {
        let type_id = type_of(res_id);
        let type_name = match self.type_specs.get(&type_id) {
            Some(ts) => ts.name.as_str(),
            None => {
                return Err(format!("Missing type spec: typeId=0x{:02x}", type_id))
            }
        };
        let initial_key = format!("{}/{}", type_name, name);
        let (final_name, registry_key) = if self.name_registry.contains(&initial_key) {
            (String::new(), format!("{}/", type_name))
        } else if is_valid_entry_name(name) {
            (name.to_string(), initial_key)
        } else {
            let renamed = format!("{}0x{:08x}", RENAMED_PREFIX, res_id);
            let key = format!("{}/{}", type_name, renamed);
            (renamed, key)
        };
        let spec = ResEntrySpec {
            res_id,
            type_id,
            id: entry_of(res_id),
            name: final_name,
        };
        self.name_registry.insert(registry_key);
        self.entry_specs.insert(res_id, spec);
        self.entry_spec_order.push(res_id);
        Ok(())
    }
    pub fn has_entry_spec(&self, type_id: u8, entry_id: u32, group_id: u8) -> bool {
        let res_id = self.resolve_alias(res_id_of(group_id, type_id, entry_id));
        self.entry_specs.contains_key(&res_id)
    }
    pub fn get_entry_spec(
        &self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
    ) -> Option<&ResEntrySpec> {
        let res_id = self.resolve_alias(res_id_of(group_id, type_id, entry_id));
        self.entry_specs.get(&res_id)
    }
    pub fn add_entry(
        &mut self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        qualifiers: &str,
        value: ResValue,
    ) -> Result<(), String> {
        self.add_entry_with_flag(group_id, type_id, entry_id, qualifiers, value, None)
    }
    pub fn add_entry_with_flag(
        &mut self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        qualifiers: &str,
        value: ResValue,
        flag: Option<(String, bool)>,
    ) -> Result<(), String> {
        let qualifiers: EntryQualifiers = Arc::from(qualifiers);
        let flag = flag.map(|(name, negated)| (Arc::from(name), negated));
        self.add_entry_with_flag_shared(group_id, type_id, entry_id, qualifiers, value, flag)
    }
    pub(crate) fn add_entry_with_flag_shared(
        &mut self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        qualifiers: EntryQualifiers,
        value: ResValue,
        flag: Option<EntryFlag>,
    ) -> Result<(), String> {
        let qualifier_id = self.intern_qualifier(&qualifiers);
        let flag_id = flag.as_ref().map(|f| self.intern_flag(f));
        self.types
            .insert((type_of(res_id_of(group_id, type_id, entry_id)), qualifiers.clone()));
        self.add_entry_with_flag_shared_id(
            group_id,
            type_id,
            entry_id,
            qualifiers,
            qualifier_id,
            value,
            flag,
            flag_id,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_entry_with_flag_shared_id(
        &mut self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        qualifiers: EntryQualifiers,
        qualifier_id: u32,
        value: ResValue,
        flag: Option<EntryFlag>,
        flag_id: Option<u32>,
    ) -> Result<(), String> {
        let res_id = self.resolve_alias(res_id_of(group_id, type_id, entry_id));
        let key = EntryKey {
            res_id,
            qualifiers: qualifier_id,
            flag: flag_id,
        };
        if self.entries.contains_key(&key) {
            return Err(format!(
                "Repeated entry: resId=0x{:08x}, config={}",
                res_id, qualifiers
            ));
        }
        if !self.entry_specs.contains_key(&res_id) {
            return Err(format!("Missing entry spec: resId=0x{:08x}", res_id));
        }
        self.entries.insert(
            key,
            ResEntry {
                res_id,
                type_id: type_of(res_id),
                id: entry_of(res_id),
                qualifier_id,
                qualifiers,
                value,
                flag,
            },
        );
        Ok(())
    }
    pub fn has_entry_with_flag_id(
        &self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        qualifier_id: u32,
        flag_id: Option<u32>,
    ) -> bool {
        let res_id = self.resolve_alias(res_id_of(group_id, type_id, entry_id));
        self.entries.contains_key(&EntryKey {
            res_id,
            qualifiers: qualifier_id,
            flag: flag_id,
        })
    }
    pub(crate) fn get_entry_mut_by_key(
        &mut self,
        res_id: u32,
        qualifiers: &EntryQualifiers,
        flag: Option<&EntryFlag>,
    ) -> Option<&mut ResEntry> {
        let qualifiers = self.qualifier_ids.get(qualifiers).copied()?;
        let flag = match flag {
            Some(f) => Some(*self.flag_ids.get(f)?),
            None => None,
        };
        self.entries.get_mut(&EntryKey {
            res_id,
            qualifiers,
            flag,
        })
    }
    pub fn get_entry(
        &self,
        group_id: u8,
        type_id: u8,
        entry_id: u32,
        qualifiers: &str,
    ) -> Option<&ResEntry> {
        let res_id = self.resolve_alias(res_id_of(group_id, type_id, entry_id));
        let qualifiers = self.qualifier_id(qualifiers)?;
        self.entries.get(&EntryKey {
            res_id,
            qualifiers,
            flag: None,
        })
    }
    pub fn list_entries(&self) -> Vec<&ResEntry> {
        self.entries.values().collect()
    }
    pub fn list_entry_specs(&self) -> Vec<&ResEntrySpec> {
        self.entry_spec_order
            .iter()
            .filter_map(|id| self.entry_specs.get(id))
            .collect()
    }
}
#[derive(Debug, Clone)]
pub struct ResOverlayable {
    pub name: String,
    pub actor: String,
    pub policies: Vec<(u32, Vec<u32>)>,
}
pub struct ResPackageGroup {
    pub id: u8,
    pub name: String,
    pub packages: Vec<ResPackage>,
}
impl ResPackageGroup {
    fn new(id: u8, name: String) -> ResPackageGroup {
        ResPackageGroup {
            id,
            name,
            packages: vec![ResPackage::new(0, 0)],
        }
    }
    pub fn base(&self) -> &ResPackage {
        &self.packages[0]
    }
    pub fn base_mut(&mut self) -> &mut ResPackage {
        &mut self.packages[0]
    }
    pub fn get_entry_spec(&self, type_id: u8, entry_id: u32) -> Option<&ResEntrySpec> {
        for pkg in &self.packages {
            if let Some(spec) = pkg.get_entry_spec(self.id, type_id, entry_id) {
                return Some(spec);
            }
        }
        None
    }
    fn get_entry(&self, type_id: u8, entry_id: u32, qualifiers: &str) -> Option<&ResEntry> {
        for pkg in &self.packages {
            if let Some(entry) = pkg.get_entry(self.id, type_id, entry_id, qualifiers) {
                return Some(entry);
            }
        }
        None
    }
    pub fn has_entry_spec(&self, type_id: u8, entry_id: u32) -> bool {
        self.packages
            .iter()
            .any(|p| p.has_entry_spec(type_id, entry_id, self.id))
    }
    pub fn list_entry_specs(&self) -> Vec<&ResEntrySpec> {
        let mut out = Vec::new();
        for pkg in &self.packages {
            out.extend(pkg.list_entry_specs());
        }
        out
    }
    pub fn list_entries(&self) -> Vec<&ResEntry> {
        let mut out = Vec::new();
        for pkg in &self.packages {
            out.extend(pkg.list_entries());
        }
        out
    }
}
pub struct ResTable {
    pub package_groups: Vec<ResPackageGroup>,
    group_indices: [u8; 256],
    pub lib_package_ids: Vec<u8>,
    pub frame_package_ids: Vec<u8>,
    pub dynamic_ref_table: Vec<(u8, String)>,
    next_package_id: u8,
    pub main_group: Option<usize>,
    pub has_sparse: bool,
    pub has_compact: bool,
    pub sparse_resources: bool,
    pub shared_library: bool,
    pub feature_flags: std::collections::BTreeSet<String>,
}
impl ResTable {
    pub fn new() -> ResTable {
        ResTable {
            package_groups: Vec::new(),
            group_indices: [u8::MAX; 256],
            lib_package_ids: Vec::new(),
            frame_package_ids: Vec::new(),
            dynamic_ref_table: Vec::new(),
            next_package_id: SYS_PACKAGE_ID + 1,
            main_group: None,
            has_sparse: false,
            has_compact: false,
            sparse_resources: false,
            shared_library: false,
            feature_flags: std::collections::BTreeSet::new(),
        }
    }
    pub fn add_package_group(
        &mut self,
        id: u8,
        name: String,
        main_loaded: bool,
    ) -> Result<usize, String> {
        if self.package_groups.iter().any(|g| g.id == id) {
            return Err(format!(
                "Repeated package group: id=0x{:02x}, name={}",
                id, name
            ));
        }
        let mut id = id;
        if id == 0 && main_loaded {
            id = match self
                .dynamic_ref_table
                .iter()
                .find(|(_, n)| *n == name)
                .map(|(i, _)| *i)
            {
                Some(existing) => existing,
                None => {
                    let mut chosen = None;
                    let mut candidate = self.next_package_id;
                    for _ in 0..=u8::MAX {
                        if candidate != 0
                            && !self.dynamic_ref_table.iter().any(|(i, _)| *i == candidate)
                            && !self.package_groups.iter().any(|g| g.id == candidate)
                        {
                            chosen = Some(candidate);
                            self.next_package_id = candidate.wrapping_add(1);
                            break;
                        }
                        candidate = candidate.wrapping_add(1);
                    }
                    chosen.ok_or_else(|| format!("No available package id for {}", name))?
                }
            };
        }
        self.package_groups.push(ResPackageGroup::new(id, name));
        let index = self.package_groups.len() - 1;
        if index < u8::MAX as usize {
            self.group_indices[id as usize] = index as u8;
        }
        Ok(index)
    }
    pub fn get_package_group_index(&self, id: u8) -> Option<usize> {
        let index = self.group_indices[id as usize];
        if index != u8::MAX && (index as usize) < self.package_groups.len() {
            Some(index as usize)
        } else {
            self.package_groups.iter().position(|g| g.id == id)
        }
    }
    pub fn main_package_group(&self) -> Option<&ResPackageGroup> {
        self.main_group.map(|i| &self.package_groups[i])
    }
    pub fn main_package(&self) -> Option<&ResPackage> {
        self.main_package_group().map(|g| g.base())
    }
    pub fn main_package_mut(&mut self) -> Option<&mut ResPackage> {
        let i = self.main_group?;
        Some(self.package_groups[i].base_mut())
    }
    pub fn add_dynamic_ref_package(&mut self, id: u8, name: &str) {
        if self.dynamic_ref_table.iter().any(|(i, _)| *i == id) {
            return;
        }
        if self.dynamic_ref_table.iter().any(|(_, n)| n == name) {
            return;
        }
        self.dynamic_ref_table.push((id, name.to_string()));
    }
    pub fn resolve_spec(&self, res_id: u32) -> Option<&ResEntrySpec> {
        let g = self.get_package_group_index(pkg_of(res_id))?;
        self.package_groups[g].get_entry_spec(type_of(res_id), entry_of(res_id))
    }
    pub fn resolve_entry(&self, res_id: u32) -> Option<&ResEntry> {
        let g = self.get_package_group_index(pkg_of(res_id))?;
        self.package_groups[g].get_entry(type_of(res_id), entry_of(res_id), "")
    }
    pub fn resolve_package_group_index(&self, id: u8) -> Option<usize> {
        self.get_package_group_index(id)
    }
    pub fn attr_meta_for(&self, res_id: u32) -> Option<AttrMeta> {
        let entry = self.resolve_entry(res_id)?;
        match &entry.value {
            ResValue::Bag(crate::res::values::BagValue::Attr(a)) => Some(AttrMeta::Attribute {
                kind: a.kind.clone(),
                attr_type: a.attr_type,
                min: a.min,
                max: a.max,
                l10n: a.l10n,
                symbols: a.symbols.clone(),
            }),
            _ => Some(AttrMeta::NotAttribute),
        }
    }
    pub fn add_value_type_to_attr(&mut self, res_id: u32, value_type: u8) {
        let Some(g) = self.get_package_group_index(pkg_of(res_id)) else {
            return;
        };
        let group = &mut self.package_groups[g];
        let alias = *group.base().aliases.get(&res_id).unwrap_or(&res_id);
        for pkg in group.packages.iter_mut() {
            let Some(qualifiers) = pkg.qualifier_id("") else {
                continue;
            };
            let key = EntryKey {
                res_id: alias,
                qualifiers,
                flag: None,
            };
            if let Some(entry) = pkg.entries.get_mut(&key) {
                if let ResValue::Bag(crate::res::values::BagValue::Attr(a)) = &mut entry.value {
                    a.add_value_type(value_type);
                }
                return;
            }
        }
    }
}
pub enum AttrMeta {
    Attribute {
        kind: AttrKind,
        attr_type: u32,
        min: i32,
        max: i32,
        l10n: u32,
        symbols: Vec<Symbol>,
    },
    NotAttribute,
}
pub const ATTR_TYPE_ANY: u32 = 0x0000FFFF;
pub type TextValue = Text;
