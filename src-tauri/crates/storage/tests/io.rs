use std::fs;
use std::path::PathBuf;

use storage::atomic::{assert_basename, atomic_write, atomic_write_string};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-storage-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn basename_accepts_plain_names() {
    for name in ["a.txt", "upprog_abc.json", "fav_user.json"] {
        assert!(assert_basename(name).is_ok(), "name={name}");
    }
}

#[test]
fn basename_rejects_path_components() {
    for name in ["", ".", "..", "a/b", "a\\b", "a\0b"] {
        let error = assert_basename(name).unwrap_err();
        assert_eq!(error.code(), "BAD_PATH", "name={name:?}");
    }
}

#[test]
fn atomic_write_creates_parent_and_replaces_content() {
    let dir = temp_dir("write");
    let path = dir.join("nested").join("data.json");

    atomic_write_string(&path, "first").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");

    atomic_write(&path, b"second").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "second");

    let leftovers = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
        .count();
    assert_eq!(leftovers, 0, "临时文件必须清理");

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn atomic_write_failure_keeps_existing_file() {
    let dir = temp_dir("failure");
    let path = dir.join("data.json");
    atomic_write_string(&path, "original").unwrap();

    let parent_is_file = dir.join("blocked");
    fs::write(&parent_is_file, b"x").unwrap();
    let error = atomic_write_string(&parent_is_file.join("data.json"), "next").unwrap_err();
    assert_eq!(error.code(), "IO");
    assert_eq!(fs::read_to_string(&path).unwrap(), "original");

    fs::remove_dir_all(&dir).unwrap();
}
