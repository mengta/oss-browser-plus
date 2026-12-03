use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use migrator::{apply_plan, ApplyOptions, EnvelopeCodec, MigrationEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::credentials::CredentialRuntime;

struct RuntimeCodec {
    runtime: CredentialRuntime,
}

impl EnvelopeCodec for RuntimeCodec {
    fn keyring_available(&self) -> bool {
        self.runtime.dek().keyring_available()
    }

    fn dek(&self) -> Option<Vec<u8>> {
        self.runtime.dek().dek()
    }
}

/// 首启迁移：账本幂等，重复启动只处理未 done 项；过程通过 `migration:state` 上报。
pub fn run(app: AppHandle, credential: CredentialRuntime) {
    let Ok(app_data) = app.path().app_data_dir() else {
        emit_failed(&app, "app data dir is unavailable");
        return;
    };
    let Some(user_data) = legacy_user_data_dir() else {
        emit_done(&app, 0, "no legacy user data");
        return;
    };
    let legacy_home = storage::legacy_data_dir().unwrap_or_else(|| user_data.clone());
    let ledger_path = app_data.join("migration-ledger.json");
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0);
    let options = ApplyOptions {
        user_data: &user_data,
        legacy_home: &legacy_home,
        app_data: &app_data,
        ledger_path: &ledger_path,
        now_ms,
    };
    let codec = RuntimeCodec {
        runtime: credential,
    };
    let mut emit = |event: &MigrationEvent| {
        let _ = app.emit("migration:state", event);
    };

    match apply_plan(&options, &codec, &mut emit) {
        Ok(report) => {
            tracing::info!(
                done = report.done,
                skipped = report.skipped,
                failed = report.failed,
                conflicts = report.conflicts.len(),
                "migration finished"
            );
        }
        Err(error) => {
            tracing::warn!(code = error.code(), "migration failed");
            emit_failed(&app, &error.message());
        }
    }
}

fn emit_done(app: &AppHandle, total: u64, message: &str) {
    let _ = app.emit(
        "migration:state",
        MigrationEvent {
            phase: "done".to_string(),
            item: String::new(),
            done: total,
            total,
            message: message.to_string(),
        },
    );
}

fn emit_failed(app: &AppHandle, message: &str) {
    let _ = app.emit(
        "migration:state",
        MigrationEvent {
            phase: "failed".to_string(),
            item: String::new(),
            done: 0,
            total: 0,
            message: message.to_string(),
        },
    );
}

pub fn legacy_user_data_dir() -> Option<PathBuf> {
    let base = legacy_base_dir()?;
    ["oss-browser", "OSS Browser", "oss-browser-plus"]
        .into_iter()
        .map(|name| base.join(name))
        .find(|candidate| is_legacy_user_data(candidate))
}

fn is_legacy_user_data(candidate: &std::path::Path) -> bool {
    candidate.join("Local Storage").is_dir()
        || candidate.join("local-storage").is_dir()
        || candidate.join("IndexedDB").is_dir()
}

#[cfg(windows)]
fn legacy_base_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn legacy_base_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn legacy_base_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
}
