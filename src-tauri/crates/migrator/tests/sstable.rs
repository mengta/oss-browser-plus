use std::path::{Path, PathBuf};

use migrator::scan_sstable;
use serde_json::Value;

fn leveldb(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/fixtures/legacy-userdata/local-storage/leveldb")
        .join(name)
}

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../test/fixtures/tauri-golden/leveldb.json"
    ))
    .expect("leveldb fixture")
}

fn expected_keys(case: usize) -> Vec<String> {
    let fixture = fixture();
    let mut keys: Vec<String> = fixture["cases"][case]["expected"]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect();
    keys.sort();
    keys
}

fn keys_of(records: &[migrator::Record]) -> Vec<String> {
    let mut keys: Vec<String> = records.iter().map(|record| record.key.clone()).collect();
    keys.sort();
    keys
}

#[test]
fn sstable_extracts_legacy_local_storage_keys() {
    let path = leveldb("000003.ldb");
    let records = scan_sstable(&path).expect("scan sstable");
    let keys = keys_of(&records);
    assert_eq!(keys, expected_keys(0));
    for required in [
        "auth-his",
        "auth-info",
        "auth-keep",
        "auth-remember",
        "mailSender",
        "enc-dek",
    ] {
        assert!(keys.iter().any(|key| key == required), "missing {required}");
    }
    assert!(records.iter().all(|record| !record.key.is_empty()));
}

#[test]
fn sstable_scan_is_read_only() {
    let path = leveldb("000003.ldb");
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    let bytes_before = std::fs::read(&path).unwrap();

    let _ = scan_sstable(&path).unwrap();

    let after = std::fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(before, after);
    assert_eq!(std::fs::read(&path).unwrap(), bytes_before);
}

#[test]
fn missing_and_corrupt_files_report_structured_reasons() {
    let missing = scan_sstable(Path::new("definitely-missing.ldb")).unwrap_err();
    assert_eq!(missing.code(), "leveldb_not_found");

    let dir = std::env::temp_dir().join(format!(
        "oss-browser-migrator-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let corrupt = dir.join("corrupt.ldb");
    std::fs::write(&corrupt, b"not a leveldb sstable").unwrap();

    let error = scan_sstable(&corrupt).unwrap_err();
    assert_eq!(error.code(), "leveldb_unparsed");
    std::fs::remove_dir_all(&dir).unwrap();
}
