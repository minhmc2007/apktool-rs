use std::path::PathBuf;

use apktool_rs::dex::model::Dex;
use apktool_rs::zip::ZipFile;

pub fn sample_apk() -> PathBuf {
    if let Ok(value) = std::env::var("APKTOOL_RS_SAMPLE_APK") {
        let path = PathBuf::from(value);
        assert!(
            path.is_file(),
            "APKTOOL_RS_SAMPLE_APK does not point to a file: {}",
            path.display()
        );
        return path;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for name in ["MACsposed-1.3.0.apk", "sample.apk"] {
        let path = root.join(name);
        if path.is_file() {
            return path;
        }
    }
    panic!(
        "sample APK not found; set APKTOOL_RS_SAMPLE_APK or place MACsposed-1.3.0.apk/sample.apk in {}",
        root.display()
    );
}

pub fn sample_zip() -> ZipFile {
    let apk = sample_apk();
    let data = std::fs::read(&apk).unwrap_or_else(|e| panic!("read {}: {}", apk.display(), e));
    ZipFile::from_bytes(data).expect("parse sample APK zip")
}

#[allow(dead_code)]
pub fn sample_dex() -> Dex {
    let zip = sample_zip();
    let data = zip.read("classes.dex").expect("sample APK has classes.dex");
    Dex::parse(&data).expect("parse sample classes.dex")
}
