// DEX (baksmali) module — full implementation lives in submodules.
pub mod format;
pub mod model;
pub mod opcodes;
pub mod reader;
pub mod res;
pub mod smali;
pub mod writer;

use std::path::Path;

thread_local! {
    static INFERRED_API_LEVEL: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

pub fn inferred_api_level() -> i32 {
    INFERRED_API_LEVEL.with(|c| c.get())
}

pub fn set_inferred_api_level(api: i32) {
    INFERRED_API_LEVEL.with(|c| {
        let cur = c.get();
        if cur == 0 || cur > api {
            c.set(api);
        }
    });
}

/// SmaliDecoder.decode: baksmali one dex file into a smali directory.
pub fn decode_dex(dex_name: &str, data: &[u8], out_dir: &Path, jobs: usize) -> Result<(), String> {
    let dex = model::Dex::parse(data)?;
    let dir_name = if dex_name != "classes.dex" {
        let stem = dex_name.strip_suffix(".dex").unwrap_or(dex_name);
        format!("smali_{}", stem.replace('/', "@"))
    } else {
        "smali".to_string()
    };
    let smali_dir = out_dir.join(dir_name);
    std::fs::create_dir_all(&smali_dir).map_err(|e| e.to_string())?;

    smali::write_all_classes(&dex, &smali_dir, jobs)?;

    let api = dex.api_level;
    INFERRED_API_LEVEL.with(|c| {
        let cur = c.get();
        if cur == 0 || cur > api {
            c.set(api);
        }
    });
    Ok(())
}

/// Builds an APK from a decoded directory (encode side).
pub fn build_dir(apk_dir: &Path, out_apk: &Path, _opts: Vec<(char, String)>) -> Result<(), String> {
    crate::build::build(apk_dir, out_apk)
}
