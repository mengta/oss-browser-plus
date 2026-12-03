use std::path::PathBuf;

use osb_core::{AppError, Envelope};
use serde_json::{json, Value};
use storage::favorites::FavoritesStore;
use storage::progress::ProgressStore;

#[derive(Clone)]
pub struct StorageRuntime {
    legacy_root: PathBuf,
}

impl StorageRuntime {
    pub fn new(legacy_root: impl Into<PathBuf>) -> Self {
        Self {
            legacy_root: legacy_root.into(),
        }
    }

    pub fn progress(&self) -> ProgressStore {
        ProgressStore::new(&self.legacy_root)
    }

    pub fn favorites(&self) -> FavoritesStore {
        FavoritesStore::new(&self.legacy_root)
    }
}

fn text_arg(args: &[Value], index: usize, field: &str) -> Result<String, AppError> {
    args.get(index)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| AppError::InvalidArg(format!("{field} is required")))
}

#[tauri::command]
pub fn storage_read_progress(
    runtime: tauri::State<'_, StorageRuntime>,
    args: Vec<Value>,
) -> Envelope<Value> {
    let name = match text_arg(&args, 0, "name") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    match runtime.progress().read(&name) {
        Ok(read) => Envelope::ok(json!({ "exists": read.exists, "content": read.content })),
        Err(error) => Envelope::from_error(&error),
    }
}

#[tauri::command]
pub fn storage_write_progress(
    runtime: tauri::State<'_, StorageRuntime>,
    args: Vec<Value>,
) -> Envelope<()> {
    let name = match text_arg(&args, 0, "name") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    let content = match text_arg(&args, 1, "content") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    match runtime.progress().write(&name, &content) {
        Ok(()) => Envelope::ok(()),
        Err(error) => Envelope::from_error(&error),
    }
}

#[tauri::command]
pub fn storage_list_progress(
    runtime: tauri::State<'_, StorageRuntime>,
    args: Vec<Value>,
) -> Envelope<Vec<String>> {
    let prefix = match text_arg(&args, 0, "prefix") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    match runtime.progress().list(&prefix) {
        Ok(names) => Envelope::ok(names),
        Err(error) => Envelope::from_error(&error),
    }
}

#[tauri::command]
pub fn storage_rename_progress(
    runtime: tauri::State<'_, StorageRuntime>,
    args: Vec<Value>,
) -> Envelope<()> {
    let from = match text_arg(&args, 0, "from") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    let to = match text_arg(&args, 1, "to") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    match runtime.progress().rename(&from, &to) {
        Ok(()) => Envelope::ok(()),
        Err(error) => Envelope::from_error(&error),
    }
}

#[tauri::command]
pub fn storage_read_favorites(
    runtime: tauri::State<'_, StorageRuntime>,
    args: Vec<Value>,
) -> Envelope<String> {
    let username = match text_arg(&args, 0, "username") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    match runtime.favorites().read(&username) {
        Ok(content) => Envelope::ok(content),
        Err(error) => Envelope::from_error(&error),
    }
}

#[tauri::command]
pub fn storage_write_favorites(
    runtime: tauri::State<'_, StorageRuntime>,
    args: Vec<Value>,
) -> Envelope<()> {
    let username = match text_arg(&args, 0, "username") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    let content = match text_arg(&args, 1, "content") {
        Ok(value) => value,
        Err(error) => return Envelope::from_error(&error),
    };
    match runtime.favorites().write(&username, &content) {
        Ok(()) => Envelope::ok(()),
        Err(error) => Envelope::from_error(&error),
    }
}
