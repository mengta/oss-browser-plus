use std::path::{Path, PathBuf};

use osb_core::AppError;
use serde_json::Value;

use crate::atomic::{assert_basename, atomic_write_string};

pub const PROGRESS_PREFIXES: [&str; 2] = ["upprog_", "downprog_"];
pub const PROGRESS_LIMIT: usize = 200;
pub const PROGRESS_SUFFIX: &str = ".json";

pub const PROGRESS_FIELDS: [&str; 9] = [
    "taskId",
    "direction",
    "bucket",
    "key",
    "localPath",
    "completedRanges",
    "checkPoints",
    "totalSize",
    "updatedAt",
];

const SENSITIVE_MARKERS: [&str; 4] = [
    "accessKeySecret",
    "securityToken",
    "AccessKeySecret",
    "stoken",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressRead {
    pub exists: bool,
    pub content: String,
}

pub struct ProgressStore {
    root: PathBuf,
}

impl ProgressStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn progress_name(&self, name: &str) -> Result<String, AppError> {
        assert_basename(name)?;
        if !is_progress_name(name) {
            return Err(AppError::InvalidArg(
                "progress name must be upprog_/downprog_ + .json".to_string(),
            ));
        }
        Ok(name.to_string())
    }

    pub fn read(&self, name: &str) -> Result<ProgressRead, AppError> {
        let name = self.progress_name(name)?;
        let path = self.root.join(name);
        match std::fs::read_to_string(&path) {
            Ok(content) => Ok(ProgressRead {
                exists: true,
                content,
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(ProgressRead {
                exists: false,
                content: String::new(),
            }),
            Err(error) => Err(AppError::Io(format!("{}: {error}", path.display()))),
        }
    }

    pub fn write(&self, name: &str, content: &str) -> Result<(), AppError> {
        let name = self.progress_name(name)?;
        if contains_sensitive(content) {
            return Err(AppError::InvalidArg(
                "progress content must not contain secrets".to_string(),
            ));
        }

        let prefix = prefix_of(&name)?;
        let path = self.root.join(&name);
        if !path.exists() {
            let existing = self.list(prefix.as_str()).unwrap_or_default().len();
            if existing >= PROGRESS_LIMIT {
                return Err(AppError::LimitExceeded(format!(
                    "{prefix} progress files exceed {PROGRESS_LIMIT}"
                )));
            }
        }

        atomic_write_string(&path, content)
    }

    pub fn list(&self, prefix: &str) -> Result<Vec<String>, AppError> {
        let prefix = match prefix {
            value if PROGRESS_PREFIXES.contains(&value) => value,
            _ => {
                return Err(AppError::InvalidArg(format!(
                    "invalid progress prefix: {prefix}"
                )))
            }
        };

        let entries = std::fs::read_dir(&self.root)
            .map_err(|error| AppError::Io(format!("{}: {error}", self.root.display())))?;
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
            .filter(|name| name.starts_with(prefix) && name.ends_with(PROGRESS_SUFFIX))
            .collect();
        names.sort();

        if names.len() > PROGRESS_LIMIT {
            return Err(AppError::LimitExceeded(format!(
                "{prefix} progress files exceed {PROGRESS_LIMIT}"
            )));
        }
        Ok(names)
    }

    pub fn rename(&self, from: &str, to: &str) -> Result<(), AppError> {
        let from = self.progress_name(from)?;
        let to = self.progress_name(to)?;
        let source = self.root.join(from);
        if !source.exists() {
            return Ok(());
        }
        std::fs::rename(&source, self.root.join(to))
            .map_err(|error| AppError::Io(format!("{}: {error}", source.display())))
    }
}

pub fn is_progress_name(name: &str) -> bool {
    name.ends_with(PROGRESS_SUFFIX)
        && PROGRESS_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
        && name.len() > PROGRESS_SUFFIX.len() + 7
}

fn prefix_of(name: &str) -> Result<String, AppError> {
    PROGRESS_PREFIXES
        .iter()
        .find(|prefix| name.starts_with(**prefix))
        .map(|prefix| prefix.to_string())
        .ok_or_else(|| AppError::InvalidArg("invalid progress name".to_string()))
}

fn contains_sensitive(content: &str) -> bool {
    SENSITIVE_MARKERS
        .iter()
        .any(|marker| content.contains(marker))
}

/// 解析旧进度文件 JSON；非对象返回 `None`。
pub fn parse_progress(content: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(content) {
        Ok(value) if value.is_object() => Some(value),
        _ => None,
    }
}
