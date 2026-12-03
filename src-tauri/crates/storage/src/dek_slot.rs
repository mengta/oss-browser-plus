use std::path::{Path, PathBuf};

use credential::dek::DekSlotStore;

use crate::atomic::atomic_write_string;

pub struct FileDekSlot {
    path: PathBuf,
}

impl FileDekSlot {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl DekSlotStore for FileDekSlot {
    fn read(&self) -> Option<String> {
        std::fs::read_to_string(&self.path)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    fn write(&self, value: &str) -> bool {
        atomic_write_string(&self.path, value).is_ok()
    }
}
