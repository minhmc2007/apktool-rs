use crate::meta::ApkInfo;
use crate::res::decoder::{DecodeConfig, ResDecoder};
use crate::zip::ZipFile;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
const NO_COMPRESS_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "wav", "mp2", "mp3", "ogg", "aac", "mpg", "mpeg", "mid", "midi",
    "smf", "jet", "rtttl", "imy", "xmf", "mp4", "m4a", "m4v", "3gp", "3gpp", "3g2", "3gpp2", "amr",
    "awb", "wma", "wmv", "webm", "webp", "mkv",
];
const RAW_DIRS: &[&str] = &["assets", "lib", "libs", "kotlin"];
fn directory_files_recursive(zip: &ZipFile) -> Vec<String> {
    fn walk(prefix: &str, names: &[String], out: &mut Vec<String>) {
        let mut dirs: Vec<String> = Vec::new();
        for full in names {
            let Some(rest) = full.strip_prefix(prefix) else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            if let Some(pos) = rest.find('/') {
                let d = &rest[..pos];
                if !dirs.iter().any(|x| x == d) {
                    dirs.push(d.to_string());
                }
            } else {
                out.push(full.clone());
            }
        }
        for d in dirs {
            let p = format!("{}{}/", prefix, d);
            walk(&p, names, out);
        }
    }
    let names = zip.file_names();
    let mut out = Vec::new();
    walk("", &names, &mut out);
    out
}
fn file_extension(name: &str) -> String {
    let sep = name.rfind('/').map(|i| i + 1).unwrap_or(0);
    let base = &name[sep..];
    match base.rfind('.') {
        Some(i) => base[i + 1..].to_string(),
        None => String::new(),
    }
}
fn is_classes_dex(name: &str) -> bool {
    let Some(rest) = name
        .strip_prefix("classes")
        .and_then(|rest| rest.strip_suffix(".dex"))
    else {
        return false;
    };
    if rest.is_empty() {
        return true;
    }
    if !rest.bytes().all(|b| b.is_ascii_digit()) || rest.starts_with('0') {
        return false;
    }
    rest != "1"
}
fn safe_join(root: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.starts_with('/') || name.contains('\0') || name.contains('\\') {
        return None;
    }
    let mut out = root.to_path_buf();
    for component in name.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return None;
        }
        out.push(component);
    }
    Some(out)
}
fn is_original_file(name: &str) -> bool {
    name == "AndroidManifest.xml" || name == "stamp-cert-sha256" || name.starts_with("META-INF/")
}
fn is_standard_file(name: &str) -> bool {
    const STANDARD: &[&str] = &[
        "classes.dex",
        "AndroidManifest.xml",
        "resources.arsc",
        "res",
        "r",
        "R",
        "lib",
        "libs",
        "assets",
        "META-INF",
        "kotlin",
    ];
    for base in STANDARD {
        if name == *base || name.starts_with(&format!("{}/", base)) {
            return true;
        }
    }
    false
}
pub fn decode(apk_path: &Path, out_dir: &Path, config: DecodeConfig) -> Result<(), String> {
    decode_inner(
        apk_path,
        out_dir,
        config,
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
    )
}
pub fn decode_inner(
    apk_path: &Path,
    out_dir: &Path,
    config: DecodeConfig,
    jobs: usize,
) -> Result<(), String> {
    if !config.force && out_dir.exists() {
        return Err(format!(
            "Destination directory already exists. Use -f switch if you want to overwrite it: {}",
            out_dir.display()
        ));
    }
    if out_dir.exists() {
        std::fs::remove_dir_all(out_dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let zip = ZipFile::open(apk_path).map_err(|e| format!("Could not open apk: {}", e))?;
    let has_sources = zip.contains("classes.dex");
    let has_manifest = zip.contains("AndroidManifest.xml");
    let has_resources = zip.contains("resources.arsc");
    let mut res_decoder = ResDecoder::new(&zip, out_dir, config.clone());
    let mut dex_files: HashSet<String> = HashSet::new();
    if has_sources && !config.no_src {
        let mut parsed: Vec<(crate::dex::model::Dex, std::path::PathBuf)> = Vec::new();
        for name in zip.file_names().iter() {
            if !is_classes_dex(name) {
                continue;
            }
            let data = zip.read(name).map_err(|e| e.to_string())?;
            let dex = crate::dex::model::Dex::parse(&data)
                .map_err(|e| format!("Could not baksmali file: {}: {}", name, e))?;
            let dir_name = if name != "classes.dex" {
                let stem = name.strip_suffix(".dex").unwrap_or(name.as_str());
                format!("smali_{}", stem.replace('/', "@"))
            } else {
                "smali".to_string()
            };
            let smali_dir = out_dir.join(dir_name);
            std::fs::create_dir_all(&smali_dir).map_err(|e| e.to_string())?;
            parsed.push((dex, smali_dir));
            dex_files.insert(name.to_string());
        }
        let refs: Vec<(&crate::dex::model::Dex, &std::path::Path)> =
            parsed.iter().map(|(d, p)| (d, p.as_path())).collect();
        crate::dex::smali::write_classes_across_dexes(&refs, jobs)
            .map_err(|e| format!("Could not baksmali sources: {}", e))?;
        let api = parsed.iter().map(|(d, _)| d.api_level).min().unwrap_or(0);
        if api > 0 {
            crate::dex::set_inferred_api_level(api);
        }
    }
    let mut res_file_map = std::collections::HashMap::new();
    if has_resources && !config.no_res {
        if config.only_manifest {
            res_decoder.load_table()?;
        } else {
            res_decoder.decode_resources()?;
            res_file_map = res_decoder.res_file_map.clone();
        }
    }
    if has_manifest && !config.no_res {
        res_decoder.decode_manifest()?;
    } else if has_manifest {
        let data = zip.read("AndroidManifest.xml").map_err(|e| e.to_string())?;
        std::fs::write(out_dir.join("AndroidManifest.xml"), data).map_err(|e| e.to_string())?;
    }
    let mut info = res_decoder.info;
    if !has_manifest || config.no_res {
        let api = crate::dex::inferred_api_level();
        if api > 0 {
            info.min_sdk_version = Some(api.to_string());
        }
    }
    let original_dir = out_dir.join("original");
    for name in zip.file_names().iter() {
        if is_original_file(name) {
            let Some(dest) = safe_join(&original_dir, name) else {
                continue;
            };
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read(name) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }
    for dir in RAW_DIRS {
        if config.no_assets && *dir == "assets" {
            continue;
        }
        let prefix = format!("{}/", dir);
        for name in zip.file_names().iter() {
            if !name.starts_with(&prefix) {
                continue;
            }
            if is_original_file(name) || dex_files.contains(name) || res_file_map.contains_key(name)
            {
                continue;
            }
            let Some(dest) = safe_join(out_dir, name) else {
                continue;
            };
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read(name) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }
    let dir_files = directory_files_recursive(&zip);
    let unknown_dir = out_dir.join("unknown");
    let mut unknown_files: Vec<(String, String)> = Vec::new();
    let mut entry_by_name: std::collections::HashMap<&str, &crate::zip::ZipEntry> =
        std::collections::HashMap::new();
    for entry in zip.entries.iter() {
        entry_by_name.entry(entry.name.as_str()).or_insert(entry);
    }
    for name in dir_files.iter() {
        if !is_standard_file(name) && !name.ends_with(".dex") && !res_file_map.contains_key(name) {
            let Some(dest) = safe_join(&unknown_dir, name) else {
                continue;
            };
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read(name) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
            if let Some(entry) = entry_by_name.get(name.as_str()) {
                unknown_files.push((name.clone(), entry.method.to_string()));
            }
        }
    }
    let mut do_not_compress: Vec<String> = Vec::new();
    for name in dir_files.iter() {
        if !is_standard_file(name) {
            continue;
        }
        let Some(entry) = entry_by_name.get(name.as_str()) else {
            continue;
        };
        if entry.method != 0 {
            continue;
        }
        let mut ext = String::new();
        if entry.uncomp_size != 0 {
            ext = file_extension(name);
        }
        let mapped = if !ext.is_empty() && NO_COMPRESS_EXTS.iter().any(|e| ext.ends_with(e)) {
            ext
        } else {
            let mut m = name.clone();
            if let Some(v) = res_file_map.get(&m) {
                m = v.clone();
            }
            m
        };
        if !do_not_compress.contains(&mapped) {
            do_not_compress.push(mapped);
        }
    }
    let apk_name = apk_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("apk");
    let apk_info = ApkInfo::from_state(
        &info,
        &config.version,
        apk_name,
        do_not_compress,
        unknown_files,
    );
    apk_info.save(out_dir).map_err(|e| e.to_string())?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classes_dex_names() {
        for name in [
            "classes.dex",
            "classes2.dex",
            "classes9.dex",
            "classes10.dex",
            "classes20.dex",
        ] {
            assert!(is_classes_dex(name), "{} should be valid", name);
        }
        for name in [
            "classes1.dex",
            "classes0.dex",
            "classes02.dex",
            "classes.dex.bak",
            "foo/classes2.dex",
            "classes-2.dex",
        ] {
            assert!(!is_classes_dex(name), "{} should be invalid", name);
        }
    }
    #[test]
    fn safe_join_rejects_traversal() {
        let root = Path::new("/tmp/out");
        assert_eq!(
            safe_join(root, "res/values/a.xml"),
            Some(PathBuf::from("/tmp/out/res/values/a.xml"))
        );
        for name in [
            "",
            "/absolute/file",
            "../evil",
            "a/../../evil",
            "a\\..\\evil",
            "a//b",
            "a/./b",
            "a\0b",
        ] {
            assert!(
                safe_join(root, name).is_none(),
                "{} should be rejected",
                name
            );
        }
    }
}
