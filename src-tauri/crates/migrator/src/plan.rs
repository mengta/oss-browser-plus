use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::coding::ScanError;
use crate::sstable::Record;
use crate::{merge_records, scan_sstable, scan_wal};

pub const ITEM_KINDS: [&str; 7] = [
    "settings",
    "ak-history",
    "auth",
    "mail",
    "dek",
    "progress",
    "sub-ak",
];

const AUTH_KEYS: [&str; 4] = ["auth-info", "auth-keep", "auth-remember", "key-authtoken"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanStatus {
    Pending,
    Done,
}

impl PlanStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PlanStatus::Pending => "pending",
            PlanStatus::Done => "done",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LedgerEntry {
    #[serde(rename = "itemKind")]
    pub item_kind: String,
    #[serde(rename = "sourceRef")]
    pub source_ref: String,
    #[serde(rename = "sourceFingerprint")]
    pub source_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub entries: Vec<LedgerEntry>,
    pub status: PlanStatus,
}

impl MigrationPlan {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn item_kinds(&self) -> Vec<&str> {
        self.entries
            .iter()
            .map(|entry| entry.item_kind.as_str())
            .collect()
    }
}

pub fn build_plan(user_data: &Path, legacy_home: &Path) -> Result<MigrationPlan, ScanError> {
    let leveldb = locate_leveldb(user_data);
    let mut records: BTreeMap<String, Option<String>> = BTreeMap::new();
    if let Some(dir) = &leveldb {
        let entries = std::fs::read_dir(dir)
            .map_err(|error| ScanError::new(crate::ScanReason::NotFound, error.to_string()))?;
        for entry in entries.filter_map(|entry| entry.ok()) {
            let path = entry.path();
            match path.extension().and_then(|value| value.to_str()) {
                Some("ldb") => {
                    for record in scan_sstable(&path)? {
                        records.insert(record.key, record.value);
                    }
                }
                Some("log") => {
                    if let Ok(wal_records) = scan_wal(&path) {
                        for record in merge_records(wal_records) {
                            records.insert(record.key, record.value);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let progress = collect_progress(legacy_home);
    let indexeddb = locate_indexeddb(user_data);
    let any_legacy = leveldb.is_some() || !progress.is_empty() || indexeddb.is_some();

    let mut entries = Vec::new();
    if leveldb.is_some() {
        let settings: Vec<(String, String)> = records
            .iter()
            .filter(|(key, _)| {
                !AUTH_KEYS.contains(&key.as_str())
                    && key.as_str() != "auth-his"
                    && key.as_str() != "mailSender"
                    && key.as_str() != "enc-dek"
            })
            .map(|(key, value)| (key.clone(), value.clone().unwrap_or_default()))
            .collect();
        entries.push(entry(
            "settings",
            "leveldb:settings",
            fingerprint_pairs(&settings),
        ));

        entries.push(entry(
            "ak-history",
            "leveldb:auth-his",
            fingerprint_pairs(&filter_pairs(&records, &["auth-his"])),
        ));
        entries.push(entry(
            "auth",
            "leveldb:auth",
            fingerprint_pairs(&filter_pairs(&records, &AUTH_KEYS)),
        ));
        entries.push(entry(
            "mail",
            "leveldb:mailSender",
            fingerprint_pairs(&filter_pairs(&records, &["mailSender"])),
        ));
        entries.push(entry(
            "dek",
            "leveldb:enc-dek",
            fingerprint_pairs(&filter_pairs(&records, &["enc-dek"])),
        ));
    }

    if !progress.is_empty() {
        let source = legacy_home.display().to_string();
        entries.push(entry(
            "progress",
            &format!("progress:{source}"),
            fingerprint_files(&progress),
        ));
    }

    if any_legacy {
        entries.push(entry(
            "sub-ak",
            "sub-ak:indexeddb",
            fingerprint_indexeddb(indexeddb.as_deref()),
        ));
    }

    Ok(MigrationPlan {
        status: if entries.is_empty() {
            PlanStatus::Done
        } else {
            PlanStatus::Pending
        },
        entries,
    })
}

fn entry(kind: &str, source_ref: &str, fingerprint: String) -> LedgerEntry {
    LedgerEntry {
        item_kind: kind.to_string(),
        source_ref: source_ref.to_string(),
        source_fingerprint: fingerprint,
    }
}

fn filter_pairs(
    records: &BTreeMap<String, Option<String>>,
    keys: &[&str],
) -> Vec<(String, String)> {
    keys.iter()
        .filter_map(|key| {
            records
                .get(*key)
                .map(|value| ((*key).to_string(), value.clone().unwrap_or_default()))
        })
        .collect()
}

fn fingerprint_pairs(pairs: &[(String, String)]) -> String {
    let mut buffer = Vec::new();
    for (key, value) in pairs {
        buffer.extend_from_slice(key.as_bytes());
        buffer.push(0);
        buffer.extend_from_slice(value.as_bytes());
        buffer.push(0);
    }
    sha256_hex(&buffer)
}

fn collect_progress(legacy_home: &Path) -> Vec<(String, Vec<u8>)> {
    let Ok(entries) = std::fs::read_dir(legacy_home) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        let is_progress = (name.starts_with("upprog_") || name.starts_with("downprog_"))
            && name.ends_with(".json");
        if !is_progress {
            continue;
        }
        if let Ok(content) = std::fs::read(&path) {
            files.push((name.to_string(), content));
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

fn fingerprint_files(files: &[(String, Vec<u8>)]) -> String {
    let mut buffer = Vec::new();
    for (name, content) in files {
        buffer.extend_from_slice(name.as_bytes());
        buffer.push(0);
        buffer.extend_from_slice(content);
        buffer.push(0);
    }
    sha256_hex(&buffer)
}

fn fingerprint_indexeddb(root: Option<&Path>) -> String {
    match root {
        Some(path) => {
            let mut entries: Vec<String> = std::fs::read_dir(path)
                .map(|items| {
                    items
                        .filter_map(|entry| entry.ok())
                        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            entries.sort();
            sha256_hex(entries.join("\n").as_bytes())
        }
        None => sha256_hex(b"sub-ak:absent"),
    }
}

pub fn locate_leveldb(user_data: &Path) -> Option<PathBuf> {
    [
        user_data.join("Local Storage").join("leveldb"),
        user_data.join("local-storage").join("leveldb"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_dir())
}

fn locate_indexeddb(user_data: &Path) -> Option<PathBuf> {
    let candidate = user_data.join("IndexedDB");
    if candidate.is_dir() {
        Some(candidate)
    } else {
        None
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn record_value(record: &Record) -> Option<&str> {
    record.value.as_deref()
}
