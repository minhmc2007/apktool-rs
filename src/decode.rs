use crate::meta::ApkInfo;
use crate::res::decoder::{DecodeConfig, ResDecoder};
use crate::zip::{ZipEntry, ZipFile};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

const NO_COMPRESS_EXTS: &[&str] = &[
    "dex", "arsc", "so", "jpg", "jpeg", "png", "gif", "wav", "mp2", "mp3", "ogg", "aac", "mpg",
    "mpeg", "mid", "midi", "smf", "jet", "rtttl", "imy", "xmf", "mp4", "m4a", "m4v", "3gp", "3gpp",
    "3g2", "3gpp2", "amr", "awb", "wma", "wmv", "webm", "webp", "mkv",
];
const RAW_DIRS: &[&str] = &["assets", "lib"];

fn cmp_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn sorted_entries(zip: &ZipFile) -> Vec<&ZipEntry> {
    let mut by_name: std::collections::HashMap<&str, &ZipEntry> = std::collections::HashMap::new();
    for entry in &zip.entries {
        if !entry.name.ends_with('/') {
            by_name.insert(entry.name.as_str(), entry);
        }
    }
    let mut out: Vec<&ZipEntry> = by_name.into_values().collect();
    out.sort_by(|a, b| cmp_utf16(&a.name, &b.name));
    out
}

fn file_extension(name: &str) -> String {
    let sep = name.rfind('/').map(|i| i as isize).unwrap_or(-1);
    let dot = name.rfind('.').map(|i| i as isize).unwrap_or(-1);
    if dot > sep {
        name[dot as usize + 1..].to_string()
    } else {
        String::new()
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

fn is_original_file(name: &str) -> bool {
    if name == "AndroidManifest.xml" || name == "stamp-cert-sha256" {
        return true;
    }
    let Some(rest) = name.strip_prefix("META-INF/") else {
        return false;
    };
    if rest.contains('/') {
        return false;
    }
    rest.strip_suffix(".RSA")
        .or_else(|| rest.strip_suffix(".SF"))
        .or_else(|| rest.strip_suffix(".MF"))
        .map(|base| !base.is_empty())
        .unwrap_or(false)
}

fn is_standard_file(name: &str) -> bool {
    name == "resources.arsc"
        || name.starts_with("assets/")
        || name.starts_with("lib/")
        || is_classes_dex(name)
        || is_original_file(name)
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
    let entries = sorted_entries(&zip);
    let has_manifest = zip.contains("AndroidManifest.xml");
    let has_resources = zip.contains("resources.arsc");
    let mut res_decoder = ResDecoder::new(&zip, out_dir, config.clone(), jobs);
    let mut res_file_map = std::collections::HashMap::new();
    let (dex_result, res_result) = std::thread::scope(|scope| {
        let dex_handle = scope.spawn(|| -> Result<HashSet<String>, String> {
            let mut dex_files: HashSet<String> = HashSet::new();
            let mut parsed: Vec<(crate::dex::model::Dex, std::path::PathBuf)> = Vec::new();
            for entry in &entries {
                if !is_classes_dex(&entry.name) {
                    continue;
                }
                if config.no_src {
                    let data = zip.read(&entry.name).map_err(|e| e.to_string())?;
                    if let Some(dest) = safe_join(out_dir, &entry.name) {
                        if let Some(parent) = dest.parent() {
                            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                        }
                        std::fs::write(&dest, data).map_err(|e| e.to_string())?;
                    }
                    continue;
                }
                let data = zip.read_entry(entry).map_err(|e| e.to_string())?;
                let dex = crate::dex::model::Dex::parse(&data)
                    .map_err(|e| format!("Could not baksmali file: {}: {}", entry.name, e))?;
                let dir_name = if entry.name != "classes.dex" {
                    let stem = entry
                        .name
                        .strip_suffix(".dex")
                        .unwrap_or(entry.name.as_str());
                    format!("smali_{}", stem.replace('/', "@"))
                } else {
                    "smali".to_string()
                };
                let smali_dir = out_dir.join(dir_name);
                std::fs::create_dir_all(&smali_dir).map_err(|e| e.to_string())?;
                parsed.push((dex, smali_dir));
                dex_files.insert(entry.name.clone());
            }
            if !parsed.is_empty() {
                let refs: Vec<(&crate::dex::model::Dex, &std::path::Path)> =
                    parsed.iter().map(|(d, p)| (d, p.as_path())).collect();
                crate::dex::smali::write_classes_across_dexes(&refs, jobs)
                    .map_err(|e| format!("Could not baksmali sources: {}", e))?;
                let api = parsed.iter().map(|(d, _)| d.api_level).min().unwrap_or(0);
                if api > 0 {
                    crate::dex::set_inferred_api_level(api);
                }
            }
            Ok(dex_files)
        });
        let res_result: Result<(), String> = (|| {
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
                std::fs::write(out_dir.join("AndroidManifest.xml"), data)
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        let dex_result = match dex_handle.join() {
            Ok(result) => result,
            Err(_) => Err("DEX worker panicked".to_string()),
        };
        (dex_result, res_result)
    });
    let dex_files = dex_result?;
    res_result?;
    let mut info = res_decoder.info;
    if !has_manifest || config.no_res {
        let api = crate::dex::inferred_api_level();
        if api > 0 {
            info.min_sdk_version = Some(api.to_string());
        }
    }
    let original_dir = out_dir.join("original");
    for entry in &entries {
        if is_original_file(&entry.name) {
            let Some(dest) = safe_join(&original_dir, &entry.name) else {
                continue;
            };
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read_entry(entry) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }
    for dir in RAW_DIRS {
        let prefix = format!("{}/", dir);
        if !entries.iter().any(|e| e.name.starts_with(&prefix)) {
            continue;
        }
        if config.no_assets && *dir == "assets" {
            continue;
        }
        for entry in &entries {
            if !entry.name.starts_with(&prefix) {
                continue;
            }
            if is_original_file(&entry.name)
                || dex_files.contains(&entry.name)
                || res_file_map.contains_key(&entry.name)
            {
                continue;
            }
            let Some(dest) = safe_join(out_dir, &entry.name) else {
                continue;
            };
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read_entry(entry) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }
    let unknown_dir = out_dir.join("unknown");
    for entry in &entries {
        if !is_standard_file(&entry.name)
            && !dex_files.contains(&entry.name)
            && !res_file_map.contains_key(&entry.name)
        {
            let Some(dest) = safe_join(&unknown_dir, &entry.name) else {
                continue;
            };
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read_entry(entry) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }
    let mut uncompressed_exts: BTreeSet<String> = BTreeSet::new();
    let mut uncompressed_files: BTreeSet<String> = BTreeSet::new();
    for entry in &entries {
        if entry.method != 0 {
            continue;
        }
        let mapped = res_file_map
            .get(&entry.name)
            .cloned()
            .unwrap_or_else(|| entry.name.clone());
        let ext = file_extension(&mapped);
        if entry.uncomp_size > 0 && !ext.is_empty() && NO_COMPRESS_EXTS.contains(&ext.as_str()) {
            uncompressed_exts.insert(ext);
        } else {
            uncompressed_files.insert(mapped);
        }
    }
    if !uncompressed_exts.is_empty() && !uncompressed_files.is_empty() {
        uncompressed_files.retain(|name| !uncompressed_exts.contains(&file_extension(name)));
    }
    let mut do_not_compress: Vec<String> = Vec::new();
    do_not_compress.extend(uncompressed_exts.into_iter());
    do_not_compress.extend(uncompressed_files.into_iter());
    let apk_name = apk_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("apk");
    let apk_info = ApkInfo::from_state(&info, &config.version, apk_name, do_not_compress);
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
    fn original_file_pattern() {
        for name in [
            "AndroidManifest.xml",
            "META-INF/CERT.RSA",
            "META-INF/CERT.SF",
            "META-INF/MANIFEST.MF",
            "stamp-cert-sha256",
        ] {
            assert!(is_original_file(name), "{} should be original", name);
        }
        for name in [
            "META-INF/xposed/java_init.list",
            "META-INF/CERT.rsa",
            "META-INF/.RSA",
            "META-INF/a/b.RSA",
            "assets/AndroidManifest.xml",
        ] {
            assert!(!is_original_file(name), "{} should not be original", name);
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
