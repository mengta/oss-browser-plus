use std::path::PathBuf;

use migrator::progress_migrate::{hashed_name, legacy_name, migrate_progress, MigrateStatus};
use storage::ProgressStore;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-prog-migrate-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const CONTENT: &str = r#"{"taskId":"t1","direction":"upload"}"#;

#[test]
fn legacy_name_is_migrated_to_hashed_name() {
    let dir = temp_dir("migrate");
    let store = ProgressStore::new(&dir);
    let legacy = legacy_name("upprog_", "LTAI-TEST-AK");
    let hashed = hashed_name("upprog_", "LTAI-TEST-AK");
    store.write(&legacy, CONTENT).unwrap();

    let outcomes = migrate_progress(&store, "LTAI-TEST-AK");
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, MigrateStatus::Migrated);
    assert_eq!(outcomes[0].to, hashed);

    assert!(!dir.join(&legacy).exists());
    assert_eq!(store.read(&hashed).unwrap().content, CONTENT);
    assert!(!hashed.contains("LTAI"));

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn failure_keeps_legacy_file_and_is_listable() {
    let dir = temp_dir("readonly");
    let store = ProgressStore::new(&dir);
    let legacy = legacy_name("upprog_", "AK-READONLY");
    let hashed = hashed_name("upprog_", "AK-READONLY");
    store.write(&legacy, CONTENT).unwrap();
    // 目标同名位置为目录，写新文件必然失败
    std::fs::create_dir_all(dir.join(&hashed)).unwrap();

    let outcomes = migrate_progress(&store, "AK-READONLY");
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, MigrateStatus::Failed);
    assert!(dir.join(&legacy).exists(), "旧文件必须保留");
    assert!(
        store.list("upprog_").unwrap().contains(&legacy),
        "兼容读取仍能列出旧名"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn repeated_migration_does_not_duplicate() {
    let dir = temp_dir("idempotent");
    let store = ProgressStore::new(&dir);
    let legacy = legacy_name("upprog_", "AK-IDEMPOTENT");
    store.write(&legacy, CONTENT).unwrap();

    let first = migrate_progress(&store, "AK-IDEMPOTENT");
    assert_eq!(first.len(), 1);
    let second = migrate_progress(&store, "AK-IDEMPOTENT");
    assert!(second.is_empty(), "旧名已不存在，第二次不产生迁移");

    assert_eq!(store.list("upprog_").unwrap().len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn existing_hashed_target_wins_and_legacy_is_removed() {
    let dir = temp_dir("target-exists");
    let store = ProgressStore::new(&dir);
    let legacy = legacy_name("downprog_", "AK-TARGET");
    let hashed = hashed_name("downprog_", "AK-TARGET");
    store.write(&legacy, r#"{"taskId":"old"}"#).unwrap();
    store.write(&hashed, r#"{"taskId":"new"}"#).unwrap();

    let outcomes = migrate_progress(&store, "AK-TARGET");
    assert_eq!(outcomes[0].status, MigrateStatus::Migrated);
    assert!(!dir.join(&legacy).exists());
    assert_eq!(store.read(&hashed).unwrap().content, r#"{"taskId":"new"}"#);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn already_hashed_ak_is_reported_without_changes() {
    let dir = temp_dir("already");
    let store = ProgressStore::new(&dir);
    let ak = "0123456789abcdef";
    let legacy = legacy_name("upprog_", ak);
    store.write(&legacy, CONTENT).unwrap();

    let outcomes = migrate_progress(&store, ak);
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].status, MigrateStatus::AlreadyHashed);
    assert!(dir.join(&legacy).exists());

    std::fs::remove_dir_all(&dir).unwrap();
}
