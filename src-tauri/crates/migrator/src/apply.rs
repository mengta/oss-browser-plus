use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use credential::{decode, encode, Format};
use osb_core::AppError;

use crate::events::MigrationEvent;
use crate::ledger::{Ledger, LedgerRecord, STATUS_DONE, STATUS_FAILED, STATUS_SKIPPED};
use crate::plan::{build_plan, locate_leveldb};
use crate::{merge_records, scan_sstable, scan_wal};

pub const SETTINGS_FILE: &str = "settings.json";
pub const AK_HISTORY_FILE: &str = "ak-history.enc";
pub const AUTH_FILE: &str = "auth.json";
pub const MAIL_FILE: &str = "mail.json";
pub const DEK_FILE: &str = "enc-dek";

const AUTH_KEYS: [&str; 4] = ["auth-info", "auth-keep", "auth-remember", "key-authtoken"];

pub trait EnvelopeCodec {
    fn keyring_available(&self) -> bool;
    fn dek(&self) -> Option<Vec<u8>>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApplyReport {
    pub done: u64,
    pub skipped: u64,
    pub failed: u64,
    pub conflicts: Vec<String>,
}

pub struct ApplyOptions<'a> {
    pub user_data: &'a Path,
    pub legacy_home: &'a Path,
    pub app_data: &'a Path,
    pub ledger_path: &'a Path,
    pub now_ms: u64,
}

enum EntryOutcome {
    Written,
    NoSource,
}

pub fn apply_plan(
    options: &ApplyOptions,
    codec: &dyn EnvelopeCodec,
    on_event: &mut dyn FnMut(&MigrationEvent),
) -> Result<ApplyReport, AppError> {
    let plan = build_plan(options.user_data, options.legacy_home).map_err(AppError::from)?;
    let mut ledger = Ledger::load(options.ledger_path);
    let mut report = ApplyReport::default();
    let records = read_leveldb_values(options.user_data)?;
    let total = plan.entries.len() as u64;

    for (index, entry) in plan.entries.iter().enumerate() {
        on_event(&MigrationEvent {
            phase: "apply".to_string(),
            item: entry.item_kind.clone(),
            done: index as u64,
            total,
            message: String::new(),
        });

        if ledger.is_done(&entry.item_kind, &entry.source_fingerprint) {
            report.skipped += 1;
            continue;
        }

        match apply_entry(entry, &records, options, codec, &mut report) {
            Ok(EntryOutcome::Written) => {
                ledger.mark(LedgerRecord::from_plan(entry, STATUS_DONE));
                report.done += 1;
            }
            Ok(EntryOutcome::NoSource) => {
                ledger.mark(LedgerRecord::from_plan(entry, STATUS_SKIPPED));
                report.skipped += 1;
            }
            Err(_) => {
                ledger.mark(LedgerRecord::from_plan(entry, STATUS_FAILED));
                report.failed += 1;
            }
        }
        let _ = ledger.save(options.ledger_path);
    }

    ledger.save(options.ledger_path)?;
    on_event(&MigrationEvent {
        phase: "done".to_string(),
        item: String::new(),
        done: total,
        total,
        message: format!(
            "done={} skipped={} failed={}",
            report.done, report.skipped, report.failed
        ),
    });
    Ok(report)
}

fn apply_entry(
    entry: &crate::plan::LedgerEntry,
    records: &BTreeMap<String, String>,
    options: &ApplyOptions,
    codec: &dyn EnvelopeCodec,
    report: &mut ApplyReport,
) -> Result<EntryOutcome, AppError> {
    match entry.item_kind.as_str() {
        "settings" => {
            let content = build_settings_json(records)?;
            write_target(
                &options.app_data.join(SETTINGS_FILE),
                &content,
                options.now_ms,
                report,
            )?;
            Ok(EntryOutcome::Written)
        }
        "ak-history" => {
            let Some(raw) = records.get("auth-his") else {
                return Ok(EntryOutcome::NoSource);
            };
            let value = migrate_value(raw, codec)
                .ok_or_else(|| AppError::Internal("auth-his cannot be migrated".to_string()))?;
            write_target(
                &options.app_data.join(AK_HISTORY_FILE),
                &value,
                options.now_ms,
                report,
            )?;
            Ok(EntryOutcome::Written)
        }
        "auth" => {
            let mut object = serde_json::Map::new();
            for key in AUTH_KEYS {
                if let Some(raw) = records.get(key) {
                    let value = migrate_value(raw, codec)
                        .ok_or_else(|| AppError::Internal(format!("{key} cannot be migrated")))?;
                    object.insert(key.to_string(), serde_json::Value::String(value));
                }
            }
            if object.is_empty() {
                return Ok(EntryOutcome::NoSource);
            }
            let content = serde_json::to_string_pretty(&serde_json::Value::Object(object))
                .map_err(|error| AppError::Internal(error.to_string()))?;
            write_target(
                &options.app_data.join(AUTH_FILE),
                &content,
                options.now_ms,
                report,
            )?;
            Ok(EntryOutcome::Written)
        }
        "mail" => {
            let Some(raw) = records.get("mailSender") else {
                return Ok(EntryOutcome::NoSource);
            };
            let value = migrate_value(raw, codec)
                .ok_or_else(|| AppError::Internal("mailSender cannot be migrated".to_string()))?;
            let content = serde_json::json!({ "mailSender": value }).to_string();
            write_target(
                &options.app_data.join(MAIL_FILE),
                &content,
                options.now_ms,
                report,
            )?;
            Ok(EntryOutcome::Written)
        }
        "dek" => {
            let Some(raw) = records.get("enc-dek") else {
                return Ok(EntryOutcome::NoSource);
            };
            write_target(
                &options.app_data.join(DEK_FILE),
                raw,
                options.now_ms,
                report,
            )?;
            Ok(EntryOutcome::Written)
        }
        "progress" | "sub-ak" => Ok(EntryOutcome::NoSource),
        _ => Ok(EntryOutcome::NoSource),
    }
}

/// v2/v2d/v1 原样保留；v0 明文用当前信封重加密。
pub fn migrate_value(raw: &str, codec: &dyn EnvelopeCodec) -> Option<String> {
    if raw.starts_with("enc:v2:") || raw.starts_with("enc:v2d:") {
        return Some(raw.to_string());
    }
    let dek = codec.dek();
    let decoded = decode(raw, dek.as_deref(), true, codec.keyring_available());
    match decoded.format {
        Format::V2 | Format::V2d | Format::V1 => Some(raw.to_string()),
        Format::V0 => {
            let plain = decoded.plain?;
            let dek = dek?;
            encode(&plain, &dek, codec.keyring_available())
        }
        Format::Empty => Some(String::new()),
        Format::Corrupt => None,
    }
}

fn build_settings_json(records: &BTreeMap<String, String>) -> Result<String, AppError> {
    let mut settings = storage::Settings::defaults();
    for (key, value) in records {
        if is_setting_key(key) {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(value) {
                let _ = settings.set(key, parsed);
            }
        }
    }
    serde_json::to_string_pretty(&settings.to_json())
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn is_setting_key(key: &str) -> bool {
    key != "auth-his" && key != "mailSender" && key != "enc-dek" && !AUTH_KEYS.contains(&key)
}

fn write_target(
    path: &Path,
    content: &str,
    now_ms: u64,
    report: &mut ApplyReport,
) -> Result<(), AppError> {
    if path.exists() {
        let existing = std::fs::read_to_string(path).unwrap_or_default();
        if existing == content {
            return Ok(());
        }
        let backup = conflict_path(path, now_ms);
        std::fs::rename(path, &backup)
            .map_err(|error| AppError::Io(format!("{}: {error}", backup.display())))?;
        report.conflicts.push(backup.display().to_string());
    }
    storage::atomic_write_string(path, content)
}

fn conflict_path(path: &Path, now_ms: u64) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("target");
    path.with_file_name(format!("{name}.conflict-{now_ms}"))
}

fn read_leveldb_values(user_data: &Path) -> Result<BTreeMap<String, String>, AppError> {
    let mut records = BTreeMap::new();
    let Some(dir) = locate_leveldb(user_data) else {
        return Ok(records);
    };
    let entries = std::fs::read_dir(&dir)
        .map_err(|error| AppError::Io(format!("{}: {error}", dir.display())))?;
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        match path.extension().and_then(|value| value.to_str()) {
            Some("ldb") => {
                for record in scan_sstable(&path).map_err(AppError::from)? {
                    records.insert(record.key, record.value.unwrap_or_default());
                }
            }
            Some("log") => {
                if let Ok(wal_records) = scan_wal(&path) {
                    for record in merge_records(wal_records) {
                        records.insert(record.key, record.value.unwrap_or_default());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(records)
}
