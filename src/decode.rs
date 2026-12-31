// ApkDecoder ported from brut.androlib.ApkDecoder.
use crate::meta::ApkInfo;
use crate::res::decoder::{ApkInfoState, DecodeConfig, ResDecoder};
use crate::zip::ZipFile;
use std::collections::HashSet;
use std::path::Path;

const NO_COMPRESS_EXTS: &[&str] = &[
    "dex", "arsc", "so", "jpg", "jpeg", "png", "gif", "wav", "mp2", "mp3", "ogg", "aac", "mpg", "mpeg", "mid", "midi",
    "smf", "jet", "rtttl", "imy", "xmf", "mp4", "m4a", "m4v", "3gp", "3gpp", "3g2", "3gpp2", "amr", "awb", "wma",
    "wmv", "webm", "webp", "mkv",
];

const RAW_DIRS: &[&str] = &["assets", "lib"];

fn is_classes_dex(name: &str) -> bool {
    // classes([2-9]|[1-9][0-9]+)?\.dex
    if let Some(rest) = name.strip_prefix("classes") {
        if let Some(n) = rest.strip_suffix(".dex") {
            if n.is_empty() {
                return true;
            }
            return n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0') || n == "0" && false;
        }
    }
    false
}

fn is_original_file(name: &str) -> bool {
    if name == "AndroidManifest.xml" {
        return true;
    }
    if let Some(rest) = name.strip_prefix("META-INF/") {
        if !rest.contains('/') {
            if let Some(dot) = rest.rfind('.') {
                let ext = &rest[dot + 1..];
                if matches!(ext, "RSA" | "SF" | "MF") {
                    return true;
                }
            }
        }
    }
    name == "stamp-cert-sha256"
}

fn is_standard_file(name: &str) -> bool {
    if name == "resources.arsc" {
        return true;
    }
    if is_classes_dex(name) || is_original_file(name) {
        return true;
    }
    for dir in RAW_DIRS {
        let prefix = format!("{}/", dir);
        if name.starts_with(&prefix) {
            return true;
        }
    }
    false
}

pub fn decode(apk_path: &Path, out_dir: &Path, config: DecodeConfig) -> Result<(), String> {
    decode_inner(apk_path, out_dir, config, std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1))
}

pub fn decode_inner(apk_path: &Path, out_dir: &Path, config: DecodeConfig, jobs: usize) -> Result<(), String> {
    if !config.force && out_dir.exists() {
        return Err(format!("Destination directory already exists. Use -f switch if you want to overwrite it: {}", out_dir.display()));
    }
    if out_dir.exists() {
        std::fs::remove_dir_all(out_dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let zip = ZipFile::open(apk_path).map_err(|e| format!("Could not open apk: {}", e))?;
    let has_sources = zip.contains("classes.dex");
    let has_manifest = zip.contains("AndroidManifest.xml");
    let has_resources = zip.contains("resources.arsc");

    let mut info = ApkInfoState::new();
    let mut res_decoder = ResDecoder::new(&zip, out_dir, config.clone());

    // Decode sources (dex -> smali): parse all dexes, then one work-stealing pool.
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

    eprintln_if_debug("decode: before resources");
    // Decode resources.
    let mut res_file_map = std::collections::HashMap::new();
    if has_resources && !config.no_res {
        if config.only_manifest {
            // Load table only.
            res_decoder.load_table()?;
        } else {
            res_decoder.decode_resources()?;
            res_file_map = res_decoder.res_file_map.clone();
        }
    }

    eprintln_if_debug("decode: before manifest");
    // Decode manifest.
    if has_manifest && !config.no_res {
        res_decoder.decode_manifest()?;
    } else if has_manifest {
        // Raw copy.
        let data = zip.read("AndroidManifest.xml").map_err(|e| e.to_string())?;
        std::fs::write(out_dir.join("AndroidManifest.xml"), data).map_err(|e| e.to_string())?;
    }

    info = res_decoder.info;
    if !has_manifest || config.no_res {
        // Store the inferred dex opcode API level as minSdkVersion.
        // (mirrors ApkDecoder.writeApkInfo)
        let api = crate::dex::inferred_api_level();
        if api > 0 {
            info.min_sdk_version = Some(api.to_string());
        }
    }

    eprintln_if_debug("decode: before copies");
    // Copy original files.
    let original_dir = out_dir.join("original");
    for name in zip.file_names().iter() {
        if is_original_file(name) {
            let dest = original_dir.join(name);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read(name) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }

    // Copy raw files (assets/, lib/).
    for dir in RAW_DIRS {
        if config.no_assets && *dir == "assets" {
            continue;
        }
        let prefix = format!("{}/", dir);
        for name in zip.file_names().iter() {
            if !name.starts_with(&prefix) {
                continue;
            }
            if is_original_file(name) || dex_files.contains(name) || res_file_map.contains_key(name) {
                continue;
            }
            let dest = out_dir.join(name);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read(name) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }

    // Copy unknown files.
    let unknown_dir = out_dir.join("unknown");
    for name in zip.file_names().iter() {
        if !is_standard_file(name) && !dex_files.contains(name) && !res_file_map.contains_key(name) {
            let dest = unknown_dir.join(name);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Ok(data) = zip.read(name) {
                std::fs::write(&dest, data).map_err(|e| e.to_string())?;
            }
        }
    }

    // Record uncompressed files.
    let mut uncompressed_exts: HashSet<String> = HashSet::new();
    let mut uncompressed_files: HashSet<String> = HashSet::new();
    for entry in zip.entries.iter() {
        if entry.method != 0 {
            continue;
        }
        let name = &entry.name;
        if entry.uncomp_size > 0 {
            let ext = name.rsplit('.').next().unwrap_or("");
            let has_dot = name.contains('.');
            if has_dot && NO_COMPRESS_EXTS.contains(&ext) {
                uncompressed_exts.insert(ext.to_string());
                continue;
            }
        }
        let mapped = res_file_map.get(name).cloned().unwrap_or_else(|| name.clone());
        uncompressed_files.insert(mapped);
    }

    // Exclude files with an already recorded extension.
    if !uncompressed_exts.is_empty() && !uncompressed_files.is_empty() {
        uncompressed_files.retain(|f| {
            let ext = f.rsplit('.').next().unwrap_or("");
            !uncompressed_exts.contains(ext)
        });
    }

    let mut do_not_compress: Vec<String> = Vec::new();
    let mut exts: Vec<String> = uncompressed_exts.into_iter().collect();
    exts.sort();
    do_not_compress.extend(exts);
    let mut files: Vec<String> = uncompressed_files.into_iter().collect();
    files.sort();
    do_not_compress.extend(files);

    let apk_info = ApkInfo::from_state(&info, &config.version, apk_path.file_name().unwrap().to_str().unwrap(), do_not_compress);
    apk_info.save(out_dir).map_err(|e| e.to_string())?;

    Ok(())
}

fn eprintln_if_debug(msg: &str) {
    if std::env::var("APKTOOL_DEBUG").is_ok() {
        eprintln!("{}", msg);
    }
}
