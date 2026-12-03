use std::path::{Path, PathBuf};

use osb_core::AppPaths;

pub fn app_paths(app_data: PathBuf, resources: PathBuf) -> AppPaths {
    AppPaths::from_env(app_data, resources)
}

pub fn legacy_data_dir() -> Option<PathBuf> {
    osb_core::paths::home_dir().map(|home| home.join(".oss-browser"))
}
pub fn migrate_legacy_files(legacy: &Path, target: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(target)?;
    let mut copied = 0;
    for entry in std::fs::read_dir(legacy)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let keep = name.ends_with(".json")
            && (name.starts_with("upprog_")
                || name.starts_with("downprog_")
                || name.starts_with("fav_"));
        if !keep {
            continue;
        }
        let to = target.join(&name);
        if to.exists() {
            continue;
        }
        std::fs::copy(entry.path(), to)?;
        copied += 1;
    }
    Ok(copied)
}
