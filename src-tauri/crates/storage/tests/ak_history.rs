use serde_json::Value;
use storage::ak_history::{AkEntry, AkHistory, AK_FIELDS};

fn entry(index: usize) -> AkEntry {
    AkEntry::new(format!("ak-{index}"), 1_700_000_000_000 + index as i64)
        .with_remark(format!("remark-{index}"))
        .with_preset_oss_path(format!("oss://bucket/prefix-{index}/"))
}

#[test]
fn keeps_latest_100_of_120_in_order() {
    let mut history = AkHistory::new(100);
    for index in 0..120 {
        history.upsert(entry(index));
    }
    assert_eq!(history.len(), 100);
    assert_eq!(history.entries()[0].access_key_id, "ak-119");
    assert_eq!(history.entries()[99].access_key_id, "ak-20");
}

#[test]
fn duplicate_upsert_moves_to_front_without_new_row() {
    let mut history = AkHistory::new(100);
    history.upsert(entry(1));
    history.upsert(entry(2));
    history.upsert(AkEntry::new("ak-1", 1_700_000_000_999).with_remark("updated"));

    assert_eq!(history.len(), 2);
    assert_eq!(history.entries()[0].access_key_id, "ak-1");
    assert_eq!(history.entries()[0].remark, "updated");
    assert_eq!(history.entries()[0].last_used_at, 1_700_000_000_999);
}

#[test]
fn serialized_fields_are_whitelisted() {
    let mut history = AkHistory::new(10);
    history.upsert(entry(1));

    let json = history.to_json();
    let object = json.as_array().unwrap()[0].as_object().unwrap();
    assert_eq!(object.len(), AK_FIELDS.len());
    for field in AK_FIELDS {
        assert!(object.contains_key(field), "missing {field}");
    }

    let rendered = serde_json::to_string(&json).unwrap();
    for forbidden in [
        "accessKeySecret",
        "securityToken",
        "AccessKeySecret",
        "stoken",
    ] {
        assert!(!rendered.contains(forbidden), "leaked {forbidden}");
    }
}

#[test]
fn remove_deletes_entry() {
    let mut history = AkHistory::new(10);
    history.upsert(entry(1));
    history.upsert(entry(2));

    assert!(history.remove("ak-1"));
    assert!(!history.remove("ak-1"));
    assert_eq!(history.len(), 1);
    assert_eq!(history.entries()[0].access_key_id, "ak-2");
}

#[test]
fn from_json_accepts_array_and_entries_wrapper() {
    let payload = serde_json::json!([
        {"accessKeyId": "ak-a", "remark": "A", "presetOssPath": "oss://b/", "lastUsedAt": 1},
        {"accessKeyId": "", "remark": "ignored"},
        {"accessKeyId": "ak-b", "lastUsedAt": 2}
    ]);
    let history = AkHistory::from_json(&payload, 100);
    assert_eq!(history.len(), 2);
    assert_eq!(history.entries()[0].access_key_id, "ak-b");

    let wrapped = serde_json::json!({
        "entries": [
            {"accessKeyId": "ak-c", "remark": "C", "presetOssPath": "", "lastUsedAt": 3}
        ]
    });
    let history = AkHistory::from_json(&wrapped, 100);
    assert_eq!(history.len(), 1);
    assert_eq!(history.entries()[0].access_key_id, "ak-c");
}

#[test]
fn save_and_load_roundtrip_without_secret_fields() {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-ak-history-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    let path = dir.join("ak-history.json");

    let mut history = AkHistory::new(100);
    history.upsert(entry(1));
    history.save(&path).unwrap();

    let content = std::fs::read_to_string(&path).unwrap();
    assert!(!content.contains("Secret"));
    assert!(!content.contains("Token"));

    let loaded = AkHistory::load(&path, 100);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.entries()[0], history.entries()[0]);

    let parsed: Value = serde_json::from_str(&content).unwrap();
    assert!(parsed.is_array());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn invalid_files_load_as_empty_history() {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-ak-invalid-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    let path = dir.join("bad.json");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "not-json").unwrap();

    assert!(AkHistory::load(&path, 100).is_empty());
    assert!(AkHistory::load(&dir.join("missing.json"), 100).is_empty());

    std::fs::remove_dir_all(&dir).unwrap();
}
