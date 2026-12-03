use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use transfer::conflict::{
    check_and_resolve, should_write, unique_path, ConflictChoice, ConflictOutcome,
};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-conflict-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn no_conflict_writes_directly() {
    let dir = temp_dir();
    let target = dir.join("a.txt");
    assert_eq!(
        check_and_resolve(&target, None),
        ConflictOutcome::NoConflict
    );
    assert!(should_write(&ConflictOutcome::NoConflict));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn pending_when_exists_and_no_choice_does_not_write() {
    let dir = temp_dir();
    let target = dir.join("a.txt");
    fs::write(&target, b"x").unwrap();
    let outcome = check_and_resolve(&target, None);
    assert_eq!(outcome, ConflictOutcome::Pending);
    assert!(!should_write(&outcome), "未确认冲突不得写盘");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn overwrite_choice() {
    let dir = temp_dir();
    let target = dir.join("a.txt");
    fs::write(&target, b"x").unwrap();
    let outcome = check_and_resolve(&target, Some(ConflictChoice::Overwrite));
    assert_eq!(outcome, ConflictOutcome::Overwrite);
    assert!(should_write(&outcome));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn skip_choice() {
    let dir = temp_dir();
    let target = dir.join("a.txt");
    fs::write(&target, b"x").unwrap();
    let outcome = check_and_resolve(&target, Some(ConflictChoice::Skip));
    assert_eq!(outcome, ConflictOutcome::Skipped);
    assert!(!should_write(&outcome));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn rename_choice_produces_unique_name() {
    let dir = temp_dir();
    let target = dir.join("a.txt");
    fs::write(&target, b"x").unwrap();
    let outcome = check_and_resolve(&target, Some(ConflictChoice::Rename));
    assert_eq!(outcome, ConflictOutcome::Renamed(dir.join("a (1).txt")));
    assert!(should_write(&outcome));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn unique_path_skips_taken_indexes() {
    let dir = temp_dir();
    fs::write(dir.join("a.txt"), b"x").unwrap();
    fs::write(dir.join("a (1).txt"), b"x").unwrap();
    assert_eq!(unique_path(&dir.join("a.txt")), dir.join("a (2).txt"));

    // 无扩展名
    fs::write(dir.join("noext"), b"x").unwrap();
    assert_eq!(unique_path(&dir.join("noext")), dir.join("noext (1)"));
    fs::remove_dir_all(&dir).ok();
}
