use std::path::PathBuf;

use apktool_rs::dex::model::Dex;
use apktool_rs::zip::ZipFile;

pub fn sample_apk() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("APKTOOL_RS_SAMPLE_APK") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for name in ["MACsposed-1.3.0.apk", "sample.apk"] {
        let path = root.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

pub fn sample_zip() -> Option<ZipFile> {
    let apk = sample_apk()?;
    let data = std::fs::read(apk).unwrap();
    Some(ZipFile::from_bytes(data).unwrap())
}

#[allow(dead_code)]
pub fn sample_dex() -> Option<Dex> {
    let zip = sample_zip()?;
    let data = zip.read("classes.dex").ok()?;
    Some(Dex::parse(&data).unwrap())
}
