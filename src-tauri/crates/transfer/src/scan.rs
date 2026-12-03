use std::fs;
use std::path::{Path, PathBuf};

use osb_core::AppError;
use serde::Serialize;

pub const SCAN_MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub relative: String,
    #[serde(rename = "isDir")]
    pub is_dir: bool,
}

fn to_relative(root: &Path, abs: &Path) -> String {
    let relative = abs.strip_prefix(root).unwrap_or(abs);
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

pub fn scan_folder(local_path: &str) -> Result<Vec<ScanEntry>, AppError> {
    if local_path.trim().is_empty() {
        return Err(AppError::InvalidArg("localPath is required".to_string()));
    }
    let meta = fs::metadata(local_path).map_err(|_| AppError::Io("path not found".to_string()))?;

    if !meta.is_dir() {
        let path = Path::new(local_path);
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        return Ok(vec![ScanEntry {
            path: local_path.to_string(),
            name: name.clone(),
            size: meta.len(),
            relative: name,
            is_dir: false,
        }]);
    }

    let root = PathBuf::from(local_path);
    let mut out = Vec::new();
    walk(&root, &root, 0, &mut out);
    Ok(out)
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<ScanEntry>) {
    if depth > SCAN_MAX_DEPTH {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let abs = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let meta = match fs::symlink_metadata(&abs) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let mut relative = to_relative(root, &abs);
            relative.push('/');
            out.push(ScanEntry {
                path: abs.to_string_lossy().to_string(),
                name,
                size: 0,
                relative,
                is_dir: true,
            });
            walk(root, &abs, depth + 1, out);
        } else if meta.is_file() {
            let relative = to_relative(root, &abs);
            out.push(ScanEntry {
                path: abs.to_string_lossy().to_string(),
                name,
                size: meta.len(),
                relative,
                is_dir: false,
            });
        }
    }
}

pub fn ensure_dirs(paths: &[String]) -> Vec<String> {
    let mut created = Vec::new();
    for path in paths {
        if path.trim().is_empty() {
            continue;
        }
        if fs::create_dir_all(path).is_ok() {
            created.push(path.clone());
        }
    }
    created
}
