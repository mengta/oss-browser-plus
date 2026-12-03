use std::fs;
use std::path::PathBuf;

use storage::progress::{
    is_progress_name, parse_progress, ProgressStore, PROGRESS_FIELDS, PROGRESS_LIMIT,
};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-progress-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

const SAMPLE: &str = r#"{
  "taskId": "t-1",
  "direction": "upload",
  "bucket": "demo-bucket",
  "key": "dir/a.txt",
  "localPath": "C:/tmp/a.txt",
  "completedRanges": [[0, 1024]],
  "checkPoints": {"crc64Str": "123"},
  "totalSize": 2048,
  "updatedAt": "2026-01-01T00:00:00.000Z"
}"#;

#[test]
fn read_missing_file_returns_empty_and_write_roundtrip() {
    let dir = temp_dir("roundtrip");
    let store = ProgressStore::new(&dir);

    let missing = store.read("upprog_abc123.json").unwrap();
    assert!(!missing.exists);
    assert_eq!(missing.content, "");

    store.write("upprog_abc123.json", SAMPLE).unwrap();
    let read = store.read("upprog_abc123.json").unwrap();
    assert!(read.exists);
    assert_eq!(read.content, SAMPLE);

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn invalid_names_and_prefixes_are_rejected() {
    let dir = temp_dir("invalid");
    let store = ProgressStore::new(&dir);

    for name in [
        "a/b.json",
        "../upprog_x.json",
        "fav_x.json",
        "upprog_x.txt",
        "upprog_.json",
    ] {
        assert!(store.read(name).is_err(), "name={name}");
    }
    for name in ["a/b.json", "other_x.json"] {
        assert!(store.write(name, "{}").is_err(), "name={name}");
    }
    for prefix in ["upprog", "fav_", ""] {
        assert!(store.list(prefix).is_err(), "prefix={prefix}");
    }

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn list_only_returns_legal_progress_files() {
    let dir = temp_dir("list");
    let store = ProgressStore::new(&dir);
    for name in [
        "upprog_a.json",
        "upprog_b.json",
        "downprog_c.json",
        "fav_x.json",
        "upprog_noext",
        "other.json",
    ] {
        fs::write(dir.join(name), "{}").unwrap();
    }

    let uploads = store.list("upprog_").unwrap();
    assert_eq!(uploads, vec!["upprog_a.json", "upprog_b.json"]);
    let downloads = store.list("downprog_").unwrap();
    assert_eq!(downloads, vec!["downprog_c.json"]);

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn limit_of_200_is_enforced_but_overwrite_is_allowed() {
    let dir = temp_dir("limit");
    let store = ProgressStore::new(&dir);
    for index in 0..PROGRESS_LIMIT {
        fs::write(dir.join(format!("upprog_{index:04}.json")), "{}").unwrap();
    }
    assert_eq!(store.list("upprog_").unwrap().len(), PROGRESS_LIMIT);

    let error = store
        .write("upprog_new.json", "{}")
        .expect_err("第 201 个应被拒绝");
    assert_eq!(error.code(), "LIMIT_EXCEEDED");

    store.write("upprog_0000.json", SAMPLE).unwrap();

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sensitive_content_is_rejected() {
    let dir = temp_dir("secret");
    let store = ProgressStore::new(&dir);

    for content in [
        r#"{"accessKeySecret":"LTAI"}"#,
        r#"{"securityToken":"sts"}"#,
        r#"{"AccessKeySecret":"LTAI"}"#,
        r#"{"stoken":"sts"}"#,
    ] {
        let error = store
            .write("upprog_abc.json", content)
            .expect_err("敏感内容应被拒绝");
        assert_eq!(error.code(), "INVALID_ARG");
    }

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn legacy_progress_sample_parses_with_all_fields() {
    let parsed = parse_progress(SAMPLE).expect("legacy sample");
    for field in PROGRESS_FIELDS {
        assert!(parsed.get(field).is_some(), "missing {field}");
    }
    assert!(parse_progress("not-json").is_none());
    assert!(parse_progress("[1,2]").is_none());
}

#[test]
fn progress_name_rules() {
    assert!(is_progress_name("upprog_abc.json"));
    assert!(is_progress_name("downprog_abc.json"));
    assert!(!is_progress_name("fav_abc.json"));
    assert!(!is_progress_name("upprog_abc.txt"));
}

#[test]
fn rename_moves_file_and_ignores_missing_source() {
    let dir = temp_dir("rename");
    let store = ProgressStore::new(&dir);
    fs::write(dir.join("upprog_old.json"), "{}").unwrap();

    store.rename("upprog_old.json", "upprog_new.json").unwrap();
    assert!(!dir.join("upprog_old.json").exists());
    assert!(dir.join("upprog_new.json").exists());

    store
        .rename("upprog_missing.json", "upprog_x.json")
        .unwrap();

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn io_error_is_reported_for_unreadable_root() {
    let dir = temp_dir("io");
    let blocker = dir.join("blocker");
    fs::write(&blocker, b"x").unwrap();
    let store = ProgressStore::new(&blocker);

    let error = store.list("upprog_").unwrap_err();
    assert_eq!(error.code(), "IO");

    fs::remove_dir_all(&dir).unwrap();
}
