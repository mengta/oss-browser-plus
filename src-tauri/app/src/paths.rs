use std::path::{Path, PathBuf};

use tauri::Manager;

use crate::branding::APP_ID;

const LEGACY_APP_ID: &str = "com.aliyun.oss-browser";

pub fn app_data_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .data_dir()
        .map(|base| base.join(APP_ID))
        .unwrap_or_else(|_| default_data_dir_with_home(None))
}

pub fn default_data_dir_with_home(home: Option<PathBuf>) -> PathBuf {
    data_root(home).join(APP_ID)
}

pub fn migrate_legacy_app_data(target: &Path) {
    let Some(legacy) = legacy_app_data_dir() else {
        return;
    };
    if legacy == target || !legacy.is_dir() {
        return;
    }
    for name in ["enc-dek", "migration-ledger.json", "transfer"] {
        let from = legacy.join(name);
        let to = target.join(name);
        if from.exists() && !to.exists() {
            let _ = copy_path(&from, &to);
        }
    }
}

fn data_root(home: Option<PathBuf>) -> PathBuf {
    let home = home
        .or_else(osb_core::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));

    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Roaming"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
    }
}

fn legacy_app_data_dir() -> Option<PathBuf> {
    osb_core::home_dir().map(|home| data_root(Some(home)).join(LEGACY_APP_ID))
}

fn copy_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_path(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(from, to)?;
    Ok(())
}
