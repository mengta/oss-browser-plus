use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use osb_core::AppError;

pub const DIALOG_PROPERTIES: [&str; 3] = ["openFile", "openDirectory", "multiSelections"];
pub const RELEASE_NOTES_LANGS: [&str; 3] = ["zh-CN", "en-US", "ja"];
pub const DETECT_TIMEOUT: Duration = Duration::from_secs(8);
pub const EMPTY_RELEASE_NOTES: &str = "暂无发布说明";

pub fn validate_dialog_properties(properties: &[String]) -> Result<(), AppError> {
    for property in properties {
        if !DIALOG_PROPERTIES.contains(&property.as_str()) {
            return Err(AppError::InvalidArg(format!(
                "dialog property {property} is not allowed"
            )));
        }
    }
    Ok(())
}

pub fn validate_dialog_default_path(default_path: Option<&str>) -> Result<(), AppError> {
    let Some(value) = default_path else {
        return Ok(());
    };
    if value.trim().is_empty() {
        return Ok(());
    }
    if Path::new(value)
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(AppError::BadPath(
            "defaultPath must not contain '..'".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_external_url(url: &str) -> Result<(), AppError> {
    let lower = url.trim().to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Ok(())
    } else {
        Err(AppError::InvalidArg(format!(
            "only http(s) urls are allowed: {url}"
        )))
    }
}

pub fn validate_item_path(raw: &str) -> Result<PathBuf, AppError> {
    let path = Path::new(raw);
    if raw.trim().is_empty() || !path.is_absolute() {
        return Err(AppError::InvalidArg(format!(
            "absolute path is required: {raw}"
        )));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(AppError::BadPath(format!(
            "path must not contain '..': {raw}"
        )));
    }
    Ok(path.to_path_buf())
}

pub fn release_notes_relative(version: &str, lang: &str) -> Result<String, AppError> {
    let parts: Vec<&str> = version.split('.').collect();
    let valid = parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty() && part.chars().all(|character| character.is_ascii_digit())
        });
    if !valid {
        return Err(AppError::BadVersion(format!(
            "version must be x.y.z: {version}"
        )));
    }
    if !RELEASE_NOTES_LANGS.contains(&lang) {
        return Err(AppError::InvalidArg(format!(
            "release notes language {lang} is not allowed"
        )));
    }
    Ok(format!("release-notes/{version}.{lang}.md"))
}

#[derive(Debug, Default)]
pub struct SelectedPathRegistry {
    paths: Mutex<HashSet<PathBuf>>,
}

impl SelectedPathRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn grant(&self, raw: &str) -> Result<PathBuf, AppError> {
        let path = validate_item_path(raw)?;
        let mut paths = match self.paths.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        paths.insert(path.clone());
        Ok(path)
    }

    pub fn contains(&self, raw: &str) -> bool {
        let path = PathBuf::from(raw);
        match self.paths.lock() {
            Ok(guard) => guard.contains(&path),
            Err(poisoned) => poisoned.into_inner().contains(&path),
        }
    }

    pub fn clear(&self) {
        let mut paths = match self.paths.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        paths.clear();
    }

    pub fn len(&self) -> usize {
        match self.paths.lock() {
            Ok(guard) => guard.len(),
            Err(poisoned) => poisoned.into_inner().len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
