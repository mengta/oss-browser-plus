use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use migrator::{merge_records, scan_sstable, scan_wal, scan_wal_bytes, WalRecord};
use serde_json::Value;

fn leveldb(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/fixtures/legacy-userdata/local-storage/leveldb")
        .join(name)
}

fn expected_keys(case: usize) -> Vec<String> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../test/fixtures/tauri-golden/leveldb.json"
    ))
    .expect("leveldb fixture");
    let mut keys: Vec<String> = fixture["cases"][case]["expected"]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect();
    keys.sort();
    keys
}

#[test]
fn wal_extracts_keys_that_only_exist_in_log() {
    let records = scan_wal(&leveldb("000004.log")).expect("scan wal");
    let merged = merge_records(records);
    let mut keys: Vec<String> = merged.iter().map(|record| record.key.clone()).collect();
    keys.sort();
    assert_eq!(keys, expected_keys(1));
}

#[test]
fn sstable_and_wal_merge_cover_all_keys() {
    let sstable = scan_sstable(&leveldb("000003.ldb")).unwrap();
    let wal = scan_wal(&leveldb("000004.log")).unwrap();
    let merged = merge_records(wal);

    let mut keys = BTreeMap::new();
    for record in sstable {
        keys.insert(record.key, record.value);
    }
    for record in merged {
        keys.insert(record.key, record.value);
    }

    let mut names: Vec<String> = keys.keys().cloned().collect();
    names.sort();
    assert_eq!(names, expected_keys(2));
}

#[test]
fn duplicate_key_keeps_latest_sequence() {
    let records = scan_wal(&leveldb("000004.log")).unwrap();
    let auth_info: Vec<&WalRecord> = records.iter().filter(|r| r.key == "auth-info").collect();
    assert!(auth_info.len() >= 2, "样本中 auth-info 应有多版本");

    let max_sequence = auth_info.iter().map(|r| r.sequence).max().unwrap();
    let merged = merge_records(records);
    let latest = merged.iter().find(|r| r.key == "auth-info").unwrap();
    assert_eq!(latest.sequence, max_sequence);

    let names: Vec<&str> = merged.iter().map(|r| r.key.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(names.len(), sorted.len(), "合并后不得有重复键");
}

#[test]
fn truncated_log_is_tolerated() {
    let data = std::fs::read(leveldb("000004.log")).unwrap();
    let half = &data[..data.len() / 2];
    let records = scan_wal_bytes(half).expect("截断尾部可容忍");
    assert!(!records.is_empty());
    let truncated_unique = merge_records(records).len();
    let full_unique = merge_records(scan_wal(&leveldb("000004.log")).unwrap()).len();
    assert!(truncated_unique <= full_unique);
}

#[test]
fn missing_wal_reports_structured_reason() {
    let error = scan_wal(Path::new("missing-000004.log")).unwrap_err();
    assert_eq!(error.code(), "leveldb_not_found");
}

#[test]
fn corrupt_log_reports_unparsed() {
    // 合法长度但非法 record 类型（9），应返回结构化原因
    let mut corrupt = vec![0u8, 0, 0, 0, 4, 0, 9];
    corrupt.extend_from_slice(b"data");
    let error = scan_wal_bytes(&corrupt).unwrap_err();
    assert_eq!(error.code(), "leveldb_unparsed");

    // 短于 record header 的尾部按截断容忍，返回空集合
    assert!(scan_wal_bytes(b"garbage-log-bytes").unwrap().is_empty());
}

#[test]
fn multi_record_fragments_are_reassembled() {
    // FULL(1) 记录、FIRST(2)+LAST(4) 分片、跨 MIDDLE(3) 片段
    let batch = write_batch(7, &[("auth-info", Some("first"))]);
    let mut log = record(TYPE_FULL, &batch);

    let second = write_batch(9, &[("auth-his", Some("second"))]);
    let split = second.len() / 2;
    log.extend(record(TYPE_FIRST, &second[..split]));
    log.extend(record(TYPE_LAST, &second[split..]));

    let mut third = write_batch(11, &[("vsc-theme", Some("dark"))]);
    let cut = third.len() / 3;
    let middle = third.split_off(cut);
    let cut2 = middle.len() / 2;
    let tail = middle[cut2..].to_vec();
    let middle = middle[..cut2].to_vec();
    log.extend(record(TYPE_FIRST, &third));
    log.extend(record(TYPE_MIDDLE, &middle));
    log.extend(record(TYPE_LAST, &tail));

    let records = scan_wal_bytes(&log).unwrap();
    let merged = merge_records(records);
    assert_eq!(merged.len(), 3);
    assert_eq!(
        merged
            .iter()
            .find(|r| r.key == "vsc-theme")
            .unwrap()
            .value
            .as_deref(),
        Some("dark")
    );
}

const TYPE_FULL: u8 = 1;
const TYPE_FIRST: u8 = 2;
const TYPE_MIDDLE: u8 = 3;
const TYPE_LAST: u8 = 4;

fn record(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    out.push(kind);
    out.extend_from_slice(payload);
    out
}

fn write_batch(sequence: u64, entries: &[(&str, Option<&str>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&sequence.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (key, value) in entries {
        let raw_key = format!("_file://\0\u{1}{key}");
        match value {
            Some(value) => {
                out.push(1);
                out.push(raw_key.len() as u8);
                out.extend_from_slice(raw_key.as_bytes());
                out.push(value.len() as u8);
                out.extend_from_slice(value.as_bytes());
            }
            None => {
                out.push(0);
                out.push(raw_key.len() as u8);
                out.extend_from_slice(raw_key.as_bytes());
            }
        }
    }
    out
}
