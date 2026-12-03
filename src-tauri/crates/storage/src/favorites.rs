use std::path::PathBuf;

use osb_core::AppError;
use serde_json::Value;

use crate::atomic::{assert_basename, atomic_write_string};

pub const FAVORITES_PREFIX: &str = "fav_";
pub const FAVORITES_SUFFIX: &str = ".json";
pub const FAVORITES_LIMIT: usize = 500;

pub struct FavoritesStore {
    root: PathBuf,
}

impl FavoritesStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn path(&self, username: &str) -> Result<PathBuf, AppError> {
        if username.is_empty() {
            return Err(AppError::InvalidArg("username is required".to_string()));
        }
        if username.contains("..") {
            return Err(AppError::InvalidArg(
                "username must not contain '..'".to_string(),
            ));
        }
        let name = format!("{FAVORITES_PREFIX}{username}{FAVORITES_SUFFIX}");
        assert_basename(&name)?;
        Ok(self.root.join(name))
    }

    pub fn read(&self, username: &str) -> Result<String, AppError> {
        let path = self.path(username)?;
        match std::fs::read_to_string(&path) {
            Ok(content) => Ok(content),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(AppError::Io(format!("{}: {error}", path.display()))),
        }
    }

    pub fn write(&self, username: &str, content: &str) -> Result<(), AppError> {
        let path = self.path(username)?;
        if let Some(count) = favorite_count(content) {
            if count > FAVORITES_LIMIT {
                return Err(AppError::LimitExceeded(format!(
                    "favorites exceed {FAVORITES_LIMIT}"
                )));
            }
        }
        atomic_write_string(&path, content)
    }
}

fn favorite_count(content: &str) -> Option<usize> {
    serde_json::from_str::<Value>(content)
        .ok()
        .and_then(|value| value.as_array().map(Vec::len))
}
