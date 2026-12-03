use std::path::{Path, PathBuf};

use migrator::{build_plan, PlanStatus, ITEM_KINDS};

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test/fixtures/legacy-userdata")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-plan-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sample_plan_generates_seven_item_kinds() {
    let root = fixture_root();
    let plan = build_plan(&root, &root.join("home")).expect("plan");

    assert_eq!(plan.status, PlanStatus::Pending);
    assert_eq!(plan.entries.len(), 7);
    for kind in ITEM_KINDS {
        assert!(
            plan.entries.iter().any(|entry| entry.item_kind == kind),
            "missing {kind}"
        );
    }
    for entry in &plan.entries {
        assert!(!entry.source_ref.is_empty());
        assert_eq!(entry.source_fingerprint.len(), 64, "sha256 hex");
        assert!(
            entry
                .source_fingerprint
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
            "lowercase hex"
        );
    }
}

#[test]
fn fingerprint_is_stable_and_scan_is_read_only() {
    let root = fixture_root();
    let leveldb = root.join("local-storage").join("leveldb");
    let progress = root.join("home").join("upprog_probe2.json");
    let before = (
        std::fs::metadata(leveldb.join("000003.ldb"))
            .unwrap()
            .modified()
            .unwrap(),
        std::fs::metadata(&progress).unwrap().modified().unwrap(),
    );

    let first = build_plan(&root, &root.join("home")).unwrap();
    let second = build_plan(&root, &root.join("home")).unwrap();
    assert_eq!(first, second);

    let after = (
        std::fs::metadata(leveldb.join("000003.ldb"))
            .unwrap()
            .modified()
            .unwrap(),
        std::fs::metadata(&progress).unwrap().modified().unwrap(),
    );
    assert_eq!(before, after);
}

#[test]
fn empty_sources_yield_done_plan() {
    let dir = temp_dir("empty");
    let user_data = dir.join("user-data");
    let home = dir.join("home");
    std::fs::create_dir_all(&user_data).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let plan = build_plan(&user_data, &home).unwrap();
    assert!(plan.is_empty());
    assert_eq!(plan.status, PlanStatus::Done);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn progress_changes_fingerprint() {
    let dir = temp_dir("progress");
    let user_data = dir.join("user-data");
    let home = dir.join("home");
    std::fs::create_dir_all(&user_data).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("upprog_abc.json"), "{}").unwrap();

    let first = build_plan(&user_data, &home).unwrap();
    std::fs::write(home.join("upprog_abc.json"), r#"{"taskId":"t1"}"#).unwrap();
    let second = build_plan(&user_data, &home).unwrap();

    let first_progress = first
        .entries
        .iter()
        .find(|entry| entry.item_kind == "progress")
        .unwrap();
    let second_progress = second
        .entries
        .iter()
        .find(|entry| entry.item_kind == "progress")
        .unwrap();
    assert_ne!(
        first_progress.source_fingerprint,
        second_progress.source_fingerprint
    );

    std::fs::remove_dir_all(&dir).unwrap();
}
