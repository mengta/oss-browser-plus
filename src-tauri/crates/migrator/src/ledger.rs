use std::collections::BTreeMap;
use std::path::Path;

use osb_core::AppError;
use serde::{Deserialize, Serialize};

use crate::plan::LedgerEntry;

pub const LEDGER_SCHEMA: u32 = 1;
pub const STATUS_DONE: &str = "done";
pub const STATUS_SKIPPED: &str = "skipped";
pub const STATUS_FAILED: &str = "failed";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerRecord {
    #[serde(rename = "itemKind")]
    pub item_kind: String,
    #[serde(rename = "sourceRef")]
    pub source_ref: String,
    #[serde(rename = "sourceFingerprint")]
    pub source_fingerprint: String,
    pub status: String,
}

impl LedgerRecord {
    pub fn from_plan(entry: &LedgerEntry, status: &str) -> Self {
        Self {
            item_kind: entry.item_kind.clone(),
            source_ref: entry.source_ref.clone(),
            source_fingerprint: entry.source_fingerprint.clone(),
            status: status.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub schema: u32,
    pub entries: Vec<LedgerRecord>,
    #[serde(default)]
    pub summary: BTreeMap<String, u64>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self::empty()
    }
}

impl Ledger {
    pub fn empty() -> Self {
        Self {
            schema: LEDGER_SCHEMA,
            entries: Vec::new(),
            summary: BTreeMap::new(),
        }
    }

    pub fn load(path: &Path) -> Self {
        let Ok(content) = std::fs::read_to_string(path) else {
            return Self::empty();
        };
        let Ok(ledger) = serde_json::from_str::<Ledger>(&content) else {
            return Self::empty();
        };
        if ledger.schema != LEDGER_SCHEMA {
            return Self::empty();
        }
        ledger
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        storage::atomic_write_string(path, &content)
    }

    pub fn mark(&mut self, record: LedgerRecord) {
        let existing = self.entries.iter_mut().find(|entry| {
            entry.item_kind == record.item_kind
                && entry.source_fingerprint == record.source_fingerprint
        });
        match existing {
            Some(entry) => {
                entry.source_ref = record.source_ref;
                entry.status = record.status;
            }
            None => self.entries.push(record),
        }
        self.recompute();
    }

    pub fn is_done(&self, item_kind: &str, source_fingerprint: &str) -> bool {
        self.entries.iter().any(|entry| {
            entry.item_kind == item_kind
                && entry.source_fingerprint == source_fingerprint
                && entry.status == STATUS_DONE
        })
    }

    pub fn counts(&self) -> (u64, u64, u64) {
        let done = self.summary.get(STATUS_DONE).copied().unwrap_or(0);
        let skipped = self.summary.get(STATUS_SKIPPED).copied().unwrap_or(0);
        let failed = self.summary.get(STATUS_FAILED).copied().unwrap_or(0);
        (done, skipped, failed)
    }

    fn recompute(&mut self) {
        let mut summary = BTreeMap::new();
        for entry in &self.entries {
            *summary.entry(entry.status.clone()).or_insert(0) += 1;
        }
        self.summary = summary;
    }
}
