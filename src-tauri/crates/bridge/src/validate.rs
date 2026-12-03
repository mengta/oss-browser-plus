use std::path::{Component, Path};

use osb_core::AppError;

pub fn require_non_empty(field: &str, value: &str) -> Result<(), AppError> {
    if value.trim().is_empty() {
        return Err(AppError::InvalidArg(format!("{field} must not be empty")));
    }
    Ok(())
}

pub fn require_range(field: &str, value: i64, min: i64, max: i64) -> Result<(), AppError> {
    if value < min || value > max {
        return Err(AppError::InvalidArg(format!(
            "{field} must be within {min}..={max}, got {value}"
        )));
    }
    Ok(())
}

pub fn require_one_of(field: &str, value: &str, allowed: &[&str]) -> Result<(), AppError> {
    if !allowed.contains(&value) {
        return Err(AppError::InvalidArg(format!(
            "{field} must be one of {allowed:?}, got {value}"
        )));
    }
    Ok(())
}

pub fn require_absolute_no_traversal(field: &str, value: &str) -> Result<(), AppError> {
    let path = Path::new(value);
    if value.trim().is_empty() || !path.is_absolute() {
        return Err(AppError::InvalidArg(format!(
            "{field} must be an absolute path"
        )));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(AppError::InvalidArg(format!(
            "{field} must not contain '..'"
        )));
    }
    Ok(())
}

pub fn require_http_url(field: &str, value: &str) -> Result<(), AppError> {
    let lower = value.trim().to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(AppError::InvalidArg(format!(
            "{field} must be an http(s) url"
        )));
    }
    Ok(())
}

pub fn require_version(field: &str, value: &str) -> Result<(), AppError> {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || part.parse::<u32>().is_err())
    {
        return Err(AppError::BadVersion(format!(
            "{field} must be x.y.z, got {value}"
        )));
    }
    Ok(())
}
