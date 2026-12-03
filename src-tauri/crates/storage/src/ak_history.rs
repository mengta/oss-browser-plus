use std::path::Path;

use osb_core::AppError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::atomic::atomic_write_string;

pub const AK_HISTORY_LIMIT: usize = 100;
pub const AK_FIELDS: [&str; 4] = ["accessKeyId", "remark", "presetOssPath", "lastUsedAt"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AkEntry {
    #[serde(rename = "accessKeyId")]
    pub access_key_id: String,
    #[serde(default)]
    pub remark: String,
    #[serde(rename = "presetOssPath", default)]
    pub preset_oss_path: String,
    #[serde(rename = "lastUsedAt", default)]
    pub last_used_at: i64,
}

impl AkEntry {
    pub fn new(access_key_id: impl Into<String>, last_used_at: i64) -> Self {
        Self {
            access_key_id: access_key_id.into(),
            remark: String::new(),
            preset_oss_path: String::new(),
            last_used_at,
        }
    }

    pub fn with_remark(mut self, remark: impl Into<String>) -> Self {
        self.remark = remark.into();
        self
    }

    pub fn with_preset_oss_path(mut self, path: impl Into<String>) -> Self {
        self.preset_oss_path = path.into();
        self
    }
}

#[derive(Debug, Clone)]
pub struct AkHistory {
    entries: Vec<AkEntry>,
    limit: usize,
}

impl AkHistory {
    pub fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            limit: limit.max(1),
        }
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    pub fn entries(&self) -> &[AkEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn upsert(&mut self, entry: AkEntry) {
        self.entries
            .retain(|item| item.access_key_id != entry.access_key_id);
        self.entries.insert(0, entry);
        while self.entries.len() > self.limit {
            let oldest = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, item)| item.last_used_at)
                .map(|(index, _)| index)
                .unwrap_or(self.entries.len() - 1);
            self.entries.remove(oldest);
        }
    }

    pub fn remove(&mut self, access_key_id: &str) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|item| item.access_key_id != access_key_id);
        self.entries.len() != before
    }

    pub fn to_json(&self) -> Value {
        Value::Array(
            self.entries
                .iter()
                .map(|entry| {
                    json!({
                        "accessKeyId": entry.access_key_id,
                        "remark": entry.remark,
                        "presetOssPath": entry.preset_oss_path,
                        "lastUsedAt": entry.last_used_at,
                    })
                })
                .collect(),
        )
    }

    pub fn from_json(value: &Value, limit: usize) -> Self {
        let mut history = Self::new(limit);
        let items = value
            .as_array()
            .cloned()
            .or_else(|| value.get("entries").and_then(Value::as_array).cloned())
            .unwrap_or_default();
        for item in items {
            if let Ok(entry) = serde_json::from_value::<AkEntry>(item) {
                if !entry.access_key_id.is_empty() {
                    history.upsert(entry);
                }
            }
        }
        history
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        let content = serde_json::to_string_pretty(&self.to_json())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        atomic_write_string(path, &content)
    }

    pub fn load(path: &Path, limit: usize) -> Self {
        match std::fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str::<Value>(&content) {
                Ok(value) => Self::from_json(&value, limit),
                Err(_) => Self::new(limit),
            },
            Err(_) => Self::new(limit),
        }
    }
}

pub fn serialize_entry(entry: &AkEntry) -> Value {
    json!({
        "accessKeyId": entry.access_key_id,
        "remark": entry.remark,
        "presetOssPath": entry.preset_oss_path,
        "lastUsedAt": entry.last_used_at,
    })
}
