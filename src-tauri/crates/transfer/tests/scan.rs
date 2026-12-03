use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use transfer::scan::{ensure_dirs, scan_folder};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_root(tag: &str) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut dir = std::env::temp_dir();
    dir.push(format!("osb-scan-{tag}-{}-{}", std::process::id(), seq));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn scan_folder_returns_files_and_dirs_with_relative_paths() {
    let root = temp_root("tree");
    fs::write(root.join("a.txt"), b"hello").unwrap();
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("sub").join("b.txt"), b"world!!").unwrap();

    let entries = scan_folder(root.to_str().unwrap()).unwrap();

    let file_a = entries
        .iter()
        .find(|entry| entry.name == "a.txt")
        .expect("a.txt");
    assert!(!file_a.is_dir);
    assert_eq!(file_a.relative, "a.txt");
    assert_eq!(file_a.size, 5);

    let dir_sub = entries
        .iter()
        .find(|entry| entry.name == "sub")
        .expect("sub");
    assert!(dir_sub.is_dir);
    assert_eq!(dir_sub.relative, "sub/", "目录 relative 以 / 结尾");

    let file_b = entries
        .iter()
        .find(|entry| entry.name == "b.txt")
        .expect("b.txt");
    assert_eq!(file_b.relative, "sub/b.txt");
    assert_eq!(file_b.size, 7);

    fs::remove_dir_all(&root).ok();
}

#[test]
fn scan_single_file_returns_one_entry() {
    let root = temp_root("single");
    let file = root.join("only.bin");
    fs::write(&file, vec![0u8; 10]).unwrap();

    let entries = scan_folder(file.to_str().unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "only.bin");
    assert!(!entries[0].is_dir);
    assert_eq!(entries[0].size, 10);

    fs::remove_dir_all(&root).ok();
}

#[test]
fn scan_missing_path_reports_io() {
    let error = scan_folder("Z:/definitely/not/here-xyz").unwrap_err();
    assert_eq!(error.code(), "IO");
}

#[test]
fn ensure_dirs_creates_nested_paths() {
    let root = temp_root("mkdir");
    let nested = root.join("x").join("y").join("z");
    let created = ensure_dirs(&[nested.to_string_lossy().to_string(), String::new()]);
    assert_eq!(created.len(), 1);
    assert!(nested.is_dir());
    fs::remove_dir_all(&root).ok();
}
