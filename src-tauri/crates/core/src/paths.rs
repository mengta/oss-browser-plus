use std::path::{Path, PathBuf};

use crate::errors::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    app_data: PathBuf,
    legacy_data: PathBuf,
    resources: PathBuf,
    pending: PathBuf,
    backup: PathBuf,
    logs: PathBuf,
}

impl AppPaths {
    pub fn new(app_data: PathBuf, resources: PathBuf, home: Option<PathBuf>) -> Self {
        let home = home.unwrap_or_else(|| PathBuf::from("."));
        let pending = app_data.join("pending");
        let backup = app_data.join("backup");
        let logs = app_data.join("logs");
        Self {
            legacy_data: home.join(".oss-browser"),
            app_data,
            resources,
            pending,
            backup,
            logs,
        }
    }

    pub fn from_env(app_data: PathBuf, resources: PathBuf) -> Self {
        Self::new(app_data, resources, home_dir())
    }

    pub fn app_data(&self) -> &Path {
        &self.app_data
    }

    pub fn legacy_data(&self) -> &Path {
        &self.legacy_data
    }

    pub fn resources(&self) -> &Path {
        &self.resources
    }

    pub fn pending(&self) -> &Path {
        &self.pending
    }

    pub fn backup(&self) -> &Path {
        &self.backup
    }

    pub fn logs(&self) -> &Path {
        &self.logs
    }

    pub fn ensure_dirs(&self) -> Result<(), AppError> {
        for dir in [&self.app_data, &self.pending, &self.backup, &self.logs] {
            std::fs::create_dir_all(dir)
                .map_err(|err| AppError::Io(format!("{}: {err}", dir.display())))?;
        }
        Ok(())
    }
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}
