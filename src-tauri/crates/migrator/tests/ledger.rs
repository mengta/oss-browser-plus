use std::path::PathBuf;

use migrator::ledger::{
    Ledger, LedgerRecord, LEDGER_SCHEMA, STATUS_DONE, STATUS_FAILED, STATUS_SKIPPED,
};
use migrator::LedgerEntry;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-ledger-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plan_entry(kind: &str, fingerprint: &str) -> LedgerEntry {
    LedgerEntry {
        item_kind: kind.to_string(),
        source_ref: format!("ref:{kind}"),
        source_fingerprint: fingerprint.to_string(),
    }
}

#[test]
fn empty_ledger_has_schema_and_zero_counts() {
    let ledger = Ledger::empty();
    assert_eq!(ledger.schema, LEDGER_SCHEMA);
    assert!(ledger.entries.is_empty());
    assert_eq!(ledger.counts(), (0, 0, 0));
}

#[test]
fn mark_and_query_by_kind_and_fingerprint() {
    let mut ledger = Ledger::empty();
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("settings", "fp-1"),
        STATUS_DONE,
    ));
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("progress", "fp-2"),
        STATUS_SKIPPED,
    ));
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("dek", "fp-3"),
        STATUS_FAILED,
    ));

    assert!(ledger.is_done("settings", "fp-1"));
    assert!(!ledger.is_done("settings", "fp-2"));
    assert!(!ledger.is_done("progress", "fp-2"));
    assert_eq!(ledger.counts(), (1, 1, 1));
}

#[test]
fn repeated_mark_upserts_without_duplicates() {
    let mut ledger = Ledger::empty();
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("settings", "fp-1"),
        STATUS_FAILED,
    ));
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("settings", "fp-1"),
        STATUS_DONE,
    ));

    assert_eq!(ledger.entries.len(), 1);
    assert_eq!(ledger.entries[0].status, STATUS_DONE);
    assert_eq!(ledger.counts(), (1, 0, 0));
}

#[test]
fn save_and_load_roundtrip_and_missing_file() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("migration-ledger.json");

    let mut ledger = Ledger::empty();
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("auth", "fp-a"),
        STATUS_DONE,
    ));
    ledger.save(&path).unwrap();

    let loaded = Ledger::load(&path);
    assert_eq!(loaded, ledger);
    assert!(Ledger::load(&dir.join("missing.json")).entries.is_empty());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn corrupt_or_wrong_schema_loads_empty() {
    let dir = temp_dir("corrupt");
    let path = dir.join("ledger.json");

    std::fs::write(&path, "not-json").unwrap();
    assert!(Ledger::load(&path).entries.is_empty());

    std::fs::write(&path, r#"{"schema":99,"entries":[]}"#).unwrap();
    assert!(Ledger::load(&path).entries.is_empty());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn write_failure_is_reported() {
    let dir = temp_dir("io");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"x").unwrap();

    let error = Ledger::empty()
        .save(&blocker.join("ledger.json"))
        .unwrap_err();
    assert_eq!(error.code(), "IO");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn ledger_serialization_has_no_credentials() {
    let mut ledger = Ledger::empty();
    ledger.mark(LedgerRecord::from_plan(
        &plan_entry("auth", "fp-a"),
        STATUS_DONE,
    ));
    let rendered = serde_json::to_string(&ledger).unwrap();
    for forbidden in ["accessKeySecret", "securityToken", "stoken", "LTAI"] {
        assert!(!rendered.contains(forbidden), "leaked {forbidden}");
    }
    for field in ["itemKind", "sourceRef", "sourceFingerprint", "status"] {
        assert!(rendered.contains(field), "missing {field}");
    }
}
