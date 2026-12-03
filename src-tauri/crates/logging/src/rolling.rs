use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const MAX_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_FILES: usize = 5;
pub const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollingPolicy {
    pub max_bytes: u64,
    pub max_files: usize,
    pub max_age: Duration,
}

impl Default for RollingPolicy {
    fn default() -> Self {
        Self {
            max_bytes: MAX_BYTES,
            max_files: MAX_FILES,
            max_age: MAX_AGE,
        }
    }
}

pub fn rotated_path(base: &Path, index: usize) -> PathBuf {
    PathBuf::from(format!("{}.{index}", base.display()))
}

pub fn rotate_if_needed(base: &Path, policy: RollingPolicy) -> std::io::Result<bool> {
    let size = match std::fs::metadata(base) {
        Ok(metadata) => metadata.len(),
        Err(_) => return Ok(false),
    };
    if size < policy.max_bytes || policy.max_files == 0 {
        return Ok(false);
    }

    for index in (1..policy.max_files).rev() {
        let from = rotated_path(base, index);
        if from.exists() {
            let _ = std::fs::rename(&from, rotated_path(base, index + 1));
        }
    }
    let _ = std::fs::rename(base, rotated_path(base, 1));
    let overflow = rotated_path(base, policy.max_files + 1);
    if overflow.exists() {
        let _ = std::fs::remove_file(overflow);
    }
    Ok(true)
}

pub fn is_expired(modified: SystemTime, now: SystemTime, max_age: Duration) -> bool {
    now.duration_since(modified)
        .map(|age| age > max_age)
        .unwrap_or(false)
}

pub fn purge_expired(
    dir: &Path,
    now: SystemTime,
    max_age: Duration,
) -> std::io::Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        if !metadata.is_file() {
            continue;
        }
        let modified = metadata.modified().unwrap_or(now);
        if is_expired(modified, now, max_age) && std::fs::remove_file(&path).is_ok() {
            removed.push(path);
        }
    }
    Ok(removed)
}
