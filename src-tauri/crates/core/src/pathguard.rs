use std::path::{Component, Path, PathBuf};

use crate::errors::AppError;

#[derive(Debug, Clone, Default)]
pub struct PathGuard {
    roots: Vec<PathBuf>,
}

impl PathGuard {
    pub fn new(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut guard = Self::default();
        for root in roots {
            let _ = guard.grant(root);
        }
        guard
    }

    pub fn grant(&mut self, root: PathBuf) -> Result<(), AppError> {
        if !root.is_absolute() {
            return Err(AppError::BadPath(format!(
                "root must be absolute: {}",
                root.display()
            )));
        }
        let normalized = normalize(&root)?;
        if !self.roots.contains(&normalized) {
            self.roots.push(normalized);
        }
        Ok(())
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub fn check(&self, raw: &str) -> Result<PathBuf, AppError> {
        let path = Path::new(raw);
        if raw.trim().is_empty() || !path.is_absolute() {
            return Err(AppError::BadPath(format!("absolute path required: {raw}")));
        }
        let normalized = normalize(path)?;
        if self.roots.iter().any(|root| under_root(&normalized, root)) {
            Ok(normalized)
        } else {
            Err(AppError::BadPath(format!("outside allowed roots: {raw}")))
        }
    }
}

fn normalize(path: &Path) -> Result<PathBuf, AppError> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(AppError::BadPath(format!(
                    "parent traversal rejected: {}",
                    path.display()
                )));
            }
            Component::Normal(part) => out.push(part),
        }
    }
    Ok(out)
}

fn under_root(path: &Path, root: &Path) -> bool {
    if path.starts_with(root) {
        return true;
    }
    if cfg!(windows) {
        let path_text = path.to_string_lossy().to_lowercase();
        let root_text = root.to_string_lossy().to_lowercase();
        return path_text == root_text || path_text.starts_with(&(root_text + "\\"));
    }
    false
}
