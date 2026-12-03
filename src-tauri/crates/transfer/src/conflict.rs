//! 下载同名冲突：三种处理（覆盖/重命名/跳过），默认不覆盖（未确认返回 Pending 不写盘）。
//! 重命名规则与旧版一致：`name (1).ext`、`name (2).ext`……直到不冲突。

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictChoice {
    Overwrite,
    Rename,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictOutcome {
    NoConflict,
    Pending,
    Overwrite,
    Renamed(PathBuf),
    Skipped,
}

/// 目标不存在 → 直接写；存在但未给选择 → Pending（暂停等确认，不写盘）；
/// 给了选择 → 覆盖 / 重命名到唯一名 / 跳过。
pub fn check_and_resolve(target: &Path, choice: Option<ConflictChoice>) -> ConflictOutcome {
    if !target.exists() {
        return ConflictOutcome::NoConflict;
    }
    match choice {
        None => ConflictOutcome::Pending,
        Some(ConflictChoice::Overwrite) => ConflictOutcome::Overwrite,
        Some(ConflictChoice::Skip) => ConflictOutcome::Skipped,
        Some(ConflictChoice::Rename) => ConflictOutcome::Renamed(unique_path(target)),
    }
}

/// 该结果是否允许继续写盘（Pending/Skipped 不写）。
pub fn should_write(outcome: &ConflictOutcome) -> bool {
    matches!(
        outcome,
        ConflictOutcome::NoConflict | ConflictOutcome::Overwrite | ConflictOutcome::Renamed(_)
    )
}

/// 生成不冲突的唯一路径：`name (1).ext`、`name (2).ext`……
pub fn unique_path(target: &Path) -> PathBuf {
    if !target.exists() {
        return target.to_path_buf();
    }
    let parent = target.parent();
    let stem = target
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = target
        .extension()
        .map(|value| value.to_string_lossy().to_string());
    for index in 1..=9_999u32 {
        let name = match &ext {
            Some(ext) => format!("{stem} ({index}).{ext}"),
            None => format!("{stem} ({index})"),
        };
        let candidate = match parent {
            Some(parent) => parent.join(&name),
            None => PathBuf::from(&name),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    target.to_path_buf()
}
