use std::collections::BTreeMap;
use std::path::Path;

use osb_core::AppError;
use serde_json::{json, Map, Value};

use crate::atomic::atomic_write_string;

pub const DEFAULT_LOG_LEVEL: &str = "info";
pub const LOG_LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];
pub const PAY_STATUSES: [&str; 2] = ["NO", "YES"];

pub const NUMERIC_KEYS: [&str; 8] = [
    "maxUploadJobCount",
    "maxDownloadJobCount",
    "uploadPartSize",
    "downloadConcurrecyPartSize",
    "uploadAndDownloadRetryTimes",
    "listObjectNum",
    "historiesLength",
    "connectTimeout",
];

pub fn numeric_bounds(key: &str) -> Option<(i64, i64)> {
    match key {
        "maxUploadJobCount" | "maxDownloadJobCount" => Some((1, 10)),
        "uploadPartSize" => Some((5, 100)),
        "downloadConcurrecyPartSize" => Some((1, 100)),
        "uploadAndDownloadRetryTimes" => Some((3, 20)),
        "listObjectNum" => Some((30, 1000)),
        "historiesLength" => Some((1, 1000)),
        "connectTimeout" => Some((1000, 600000)),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    values: BTreeMap<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::defaults()
    }
}

impl Settings {
    pub fn defaults() -> Self {
        let mut values = BTreeMap::new();
        values.insert("maxUploadJobCount".to_string(), json!(3));
        values.insert("maxDownloadJobCount".to_string(), json!(1));
        values.insert("uploadPartSize".to_string(), json!(10));
        values.insert("downloadConcurrecyPartSize".to_string(), json!(5));
        values.insert("uploadAndDownloadRetryTimes".to_string(), json!(5));
        values.insert("listObjectNum".to_string(), json!(500));
        values.insert("historiesLength".to_string(), json!(100));
        values.insert("connectTimeout".to_string(), json!(60000));
        values.insert("getRequestPayStatus".to_string(), json!("NO"));
        values.insert("logLevel".to_string(), json!(DEFAULT_LOG_LEVEL));
        Self { values }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn set(&mut self, key: &str, value: Value) -> Result<(), AppError> {
        if !self.values.contains_key(key) {
            return Err(AppError::InvalidArg(format!("unknown setting: {key}")));
        }
        if !validate(key, &value) {
            return Err(AppError::InvalidArg(format!(
                "invalid value for setting {key}"
            )));
        }
        self.values.insert(key.to_string(), value);
        Ok(())
    }

    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        for (key, value) in &self.values {
            object.insert(key.clone(), value.clone());
        }
        object.insert(
            "legacyMirror".to_string(),
            json!({
                "downloadConcurrencyPart": self.values.get("downloadConcurrecyPartSize").cloned().unwrap_or(json!(5)),
                "retryTimes": self.values.get("uploadAndDownloadRetryTimes").cloned().unwrap_or(json!(5)),
                "requestPayer": self.pay_status() == "YES",
            }),
        );
        Value::Object(object)
    }

    pub fn from_json(value: &Value) -> Self {
        let mut settings = Self::defaults();
        if let Some(source) = value.as_object() {
            for key in settings.values.keys().cloned().collect::<Vec<_>>() {
                if let Some(candidate) = source.get(&key) {
                    if validate(&key, candidate) {
                        settings.values.insert(key, candidate.clone());
                    }
                }
            }
        }
        settings
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        let content = serde_json::to_string_pretty(&self.to_json())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        atomic_write_string(path, &content)
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str::<Value>(&content) {
                Ok(value) => Self::from_json(&value),
                Err(_) => Self::defaults(),
            },
            Err(_) => Self::defaults(),
        }
    }

    fn pay_status(&self) -> &str {
        self.values
            .get("getRequestPayStatus")
            .and_then(Value::as_str)
            .unwrap_or("NO")
    }
}

pub fn validate(key: &str, value: &Value) -> bool {
    if let Some((min, max)) = numeric_bounds(key) {
        return value
            .as_i64()
            .map(|number| number >= min && number <= max)
            .unwrap_or(false);
    }
    match key {
        "getRequestPayStatus" => value
            .as_str()
            .map(|text| PAY_STATUSES.contains(&text))
            .unwrap_or(false),
        "logLevel" => value
            .as_str()
            .map(|text| LOG_LEVELS.contains(&text))
            .unwrap_or(false),
        _ => false,
    }
}
