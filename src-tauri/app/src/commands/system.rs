use std::path::PathBuf;
use std::sync::Mutex;

use bridge::system as spec;
use osb_core::{AppError, Envelope, ErrEnvelope};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, WebviewWindow, Wry};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub const MEDIA_NOT_READY: &str = "static server is not ready";

#[derive(Debug, Default)]
pub struct MediaRuntime {
    port: Mutex<Option<u16>>,
    errors: Mutex<Vec<String>>,
    token: Mutex<Option<media_server::token::PathToken>>,
}

impl MediaRuntime {
    pub fn mark_ready(&self, port: u16) {
        if let Ok(mut guard) = self.port.lock() {
            *guard = Some(port);
        }
        if let Ok(mut guard) = self.errors.lock() {
            guard.clear();
        }
    }

    pub fn mark_failed(&self, errors: Vec<String>) {
        if let Ok(mut guard) = self.port.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.errors.lock() {
            *guard = errors;
        }
    }

    pub fn mark_ready_with_token(&self, port: u16, token: media_server::token::PathToken) {
        self.mark_ready(port);
        if let Ok(mut guard) = self.token.lock() {
            *guard = Some(token);
        }
    }

    /// 为相对 /static 的路径签发完整可访问 URL（目录级 token，同目录子资源可复用）。
    pub fn static_url(&self, path: &str) -> Option<String> {
        let port = {
            let guard = self.port.lock().ok()?;
            *guard
        }?;
        let token = {
            let guard = self.token.lock().ok()?;
            guard.clone()
        }?;
        let scope = media_server::token::directory_of(path);
        Some(format!(
            "http://127.0.0.1:{port}/static/{path}?token={}",
            token.issue(scope)
        ))
    }

    pub fn snapshot(&self) -> (Option<u16>, Vec<String>) {
        let port = self.port.lock().map(|guard| *guard).unwrap_or(None);
        let errors = self
            .errors
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        (port, errors)
    }
}

#[derive(Debug, Default, Deserialize)]
struct DialogOptions {
    #[serde(default)]
    properties: Vec<String>,
    #[serde(default, rename = "defaultPath")]
    default_path: Option<String>,
}

fn arg_str(args: &[Value], index: usize, field: &str) -> Result<String, AppError> {
    args.get(index)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| AppError::InvalidArg(format!("{field} is required at args[{index}]")))
}

fn fail<T>(error: &AppError) -> Envelope<T> {
    Envelope::Err(ErrEnvelope::from_error(error))
}

fn dialog_options(args: &[Value]) -> DialogOptions {
    args.first()
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

fn probe_target(template: &str) -> Result<(String, u16), AppError> {
    let trimmed = template.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidArg(
            "endpoint template is empty".to_string(),
        ));
    }
    let (scheme, rest) = trimmed.split_once("://").unwrap_or(("https", trimmed));
    let authority = rest.split('/').next().unwrap_or("").trim();
    if authority.is_empty() || authority.contains('{') || authority.contains('}') {
        return Err(AppError::InvalidArg(format!(
            "endpoint template is not resolvable: {template}"
        )));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (
            host.to_string(),
            port.parse::<u16>()
                .map_err(|_| AppError::InvalidArg(format!("invalid port in {template}")))?,
        ),
        None => (
            authority.to_string(),
            if scheme.eq_ignore_ascii_case("http") {
                80
            } else {
                443
            },
        ),
    };
    if host.is_empty() || (!host.contains('.') && host != "localhost") {
        return Err(AppError::InvalidArg(format!(
            "cannot resolve host from {template}"
        )));
    }
    Ok((host, port))
}

#[tauri::command]
pub fn system_get_static_server_port(runtime: tauri::State<'_, MediaRuntime>) -> Envelope<u16> {
    let (port, errors) = runtime.snapshot();
    match port {
        Some(value) => Envelope::ok(value),
        None => Envelope::Err(ErrEnvelope::new(
            "UNAVAILABLE",
            format!("{MEDIA_NOT_READY}: {}", errors.join("; ")),
        )),
    }
}

#[tauri::command]
pub fn system_open_dev_tools(window: WebviewWindow<Wry>) -> Envelope<bool> {
    #[cfg(debug_assertions)]
    {
        window.open_devtools();
        Envelope::ok(true)
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = window;
        Envelope::Err(ErrEnvelope::new(
            "UNAVAILABLE",
            "devtools are disabled in release builds".to_string(),
        ))
    }
}

#[tauri::command]
pub fn system_refresh_page(window: WebviewWindow<Wry>) -> Envelope<bool> {
    Envelope::ok(window.eval("window.location.reload()").is_ok())
}

#[tauri::command]
pub fn system_open_external(app: AppHandle, args: Vec<Value>) -> Envelope<bool> {
    let url = match arg_str(&args, 0, "url") {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    if let Err(error) = spec::validate_external_url(&url) {
        return fail(&error);
    }
    Envelope::ok(app.opener().open_url(url, None::<&str>).is_ok())
}

#[tauri::command]
pub async fn system_show_open_dialog(app: AppHandle, args: Vec<Value>) -> Envelope<Value> {
    let registry = app.state::<spec::SelectedPathRegistry>();
    let options = dialog_options(&args);
    if let Err(error) = spec::validate_dialog_properties(&options.properties) {
        return fail(&error);
    }
    if let Err(error) = spec::validate_dialog_default_path(options.default_path.as_deref()) {
        return fail(&error);
    }

    let wants_directory = options
        .properties
        .iter()
        .any(|value| value == "openDirectory");
    let multiple = options
        .properties
        .iter()
        .any(|value| value == "multiSelections");

    let mut builder = app.dialog().file();
    if let Some(directory) = options.default_path.as_deref() {
        if !directory.trim().is_empty() {
            builder = builder.set_directory(directory);
        }
    }

    let picked: Vec<PathBuf> = if wants_directory {
        let paths = if multiple {
            builder.blocking_pick_folders()
        } else {
            builder.blocking_pick_folder().map(|single| vec![single])
        };
        paths.unwrap_or_default()
    } else {
        let paths = if multiple {
            builder.blocking_pick_files()
        } else {
            builder.blocking_pick_file().map(|single| vec![single])
        };
        paths.unwrap_or_default()
    }
    .into_iter()
    .filter_map(|file_path| file_path.as_path().map(PathBuf::from))
    .collect();

    let mut granted = Vec::new();
    for path in picked {
        let text = path.to_string_lossy().to_string();
        if registry.grant(&text).is_ok() {
            granted.push(text);
        }
    }

    Envelope::ok(json!({ "canceled": granted.is_empty(), "filePaths": granted }))
}

#[tauri::command]
pub fn system_show_item_in_folder(app: AppHandle, args: Vec<Value>) -> Envelope<bool> {
    let raw = match arg_str(&args, 0, "path") {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let path = match spec::validate_item_path(&raw) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    Envelope::ok(app.opener().reveal_item_in_dir(path).is_ok())
}

#[tauri::command]
pub fn system_clipboard_read_text(app: AppHandle) -> Envelope<String> {
    match app.clipboard().read_text() {
        Ok(text) => Envelope::ok(text),
        Err(error) => fail(&AppError::Internal(error.to_string())),
    }
}

#[tauri::command]
pub fn system_clipboard_write_text(app: AppHandle, args: Vec<Value>) -> Envelope<bool> {
    let text = match arg_str(&args, 0, "text") {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    Envelope::ok(app.clipboard().write_text(text).is_ok())
}

#[tauri::command]
pub fn system_read_release_notes(app: AppHandle, args: Vec<Value>) -> Envelope<Value> {
    let version = match arg_str(&args, 0, "version") {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let lang = args
        .get(1)
        .and_then(Value::as_str)
        .unwrap_or("zh-CN")
        .to_string();
    let lang_relative = match spec::release_notes_relative(&version, &lang) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let base_relative = format!("release-notes/{version}.md");

    let mut bases: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(resources) = app.path().resource_dir() {
        bases.push(resources);
    }
    if let Ok(app_data) = app.path().app_data_dir() {
        bases.push(app_data);
    }
    if let Ok(cwd) = std::env::current_dir() {
        bases.push(cwd.clone());
        bases.push(cwd.join("dist"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            bases.push(dir.to_path_buf());
            bases.push(dir.join("dist"));
            bases.push(dir.join("../dist"));
            bases.push(dir.join("../../dist"));
        }
    }

    for base in &bases {
        for relative in [&lang_relative, &base_relative] {
            if let Ok(markdown) = std::fs::read_to_string(base.join(relative)) {
                return Envelope::ok(json!({ "found": true, "markdown": markdown }));
            }
        }
    }
    Envelope::ok(json!({ "found": false, "markdown": spec::EMPTY_RELEASE_NOTES }))
}

#[tauri::command]
pub fn system_report_error(app: AppHandle, args: Vec<Value>) -> Envelope<bool> {
    let payload = args.first().cloned().unwrap_or(Value::Null);
    let message = payload
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("renderer error")
        .to_string();
    let logger = app.state::<logging::Logger>();
    if !logger.allow_renderer_error(&message) {
        return Envelope::ok(false);
    }
    let redacted = logging::redact(&payload.to_string());
    tracing::error!(event = logging::EVENT_APP_IPC_ERROR, payload = %redacted);
    Envelope::ok(true)
}

#[tauri::command]
pub async fn system_detect_internal_endpoint(args: Vec<Value>) -> Envelope<Value> {
    let template = match arg_str(&args, 0, "eptpl") {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let (host, port) = match probe_target(&template) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };

    let supported = matches!(
        tokio::time::timeout(
            spec::DETECT_TIMEOUT,
            tokio::net::TcpStream::connect((host.as_str(), port)),
        )
        .await,
        Ok(Ok(_))
    );
    Envelope::ok(json!({ "internalSupported": supported }))
}

#[tauri::command]
pub fn system_get_static_url(
    runtime: tauri::State<'_, MediaRuntime>,
    args: Vec<Value>,
) -> Envelope<String> {
    let raw = match arg_str(&args, 0, "path") {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let path = raw.trim();
    if path.is_empty()
        || path.starts_with('/')
        || path.split(['/', '\\']).any(|segment| segment == "..")
    {
        return fail(&AppError::InvalidArg("invalid static path".to_string()));
    }
    match runtime.static_url(path) {
        Some(url) => Envelope::ok(url),
        None => fail(&AppError::Internal(MEDIA_NOT_READY.to_string())),
    }
}
