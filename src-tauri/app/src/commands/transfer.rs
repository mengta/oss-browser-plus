use std::sync::Arc;

use osb_core::{AppError, Envelope, ErrEnvelope};
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use transfer::download::DownloadOptions;
use transfer::manager::{ClientFactory, TransferManager};
use transfer::scan::{ensure_dirs, scan_folder, ScanEntry};
use transfer::task::TaskSnapshot;
use transfer::upload::UploadOptions;

fn fail<T>(error: &AppError) -> Envelope<T> {
    Envelope::Err(ErrEnvelope::from_error(error))
}

#[derive(Clone)]
struct Auth {
    access_key_id: String,
    access_key_secret: String,
    security_token: Option<String>,
    endpoint: Option<String>,
    region: Option<String>,
    request_payer: bool,
    connect_timeout_ms: u64,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
}

fn parse_auth(args: &[Value]) -> Result<Auth, AppError> {
    let value = args
        .iter()
        .rev()
        .find(|item| item.get("accessKeyId").is_some())
        .ok_or_else(|| AppError::InvalidArg("accessKeyId is required".to_string()))?;
    Ok(Auth {
        access_key_id: text(value, "accessKeyId")
            .ok_or_else(|| AppError::InvalidArg("accessKeyId is required".to_string()))?,
        access_key_secret: text(value, "accessKeySecret").unwrap_or_default(),
        security_token: text(value, "securityToken"),
        endpoint: text(value, "endpoint"),
        region: text(value, "region"),
        request_payer: value
            .get("requestPayer")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                value
                    .get("requestpaystatus")
                    .and_then(Value::as_str)
                    .map(|status| status.eq_ignore_ascii_case("YES"))
                    .unwrap_or(false)
            }),
        connect_timeout_ms: value
            .get("connectTimeout")
            .and_then(Value::as_u64)
            .unwrap_or(60_000)
            .max(1),
    })
}

fn region_endpoint(region: &str) -> String {
    let trimmed = region.trim();
    if trimmed.starts_with("oss-") {
        format!("{trimmed}.aliyuncs.com")
    } else {
        format!("oss-{trimmed}.aliyuncs.com")
    }
}

fn build_client(auth: &Auth) -> Result<OssClient, AppError> {
    let raw = auth
        .endpoint
        .clone()
        .or_else(|| auth.region.as_deref().map(region_endpoint))
        .unwrap_or_else(|| "oss-cn-hangzhou.aliyuncs.com".to_string());
    let host = raw
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let http = HttpClient::new(HttpConfig {
        connect_timeout: std::time::Duration::from_millis(auth.connect_timeout_ms),
        request_timeout: std::time::Duration::from_secs(3600),
        retry_times: 2,
        request_payer: auth.request_payer,
    })?;
    let mut credentials =
        OssCredentials::new(auth.access_key_id.clone(), auth.access_key_secret.clone());
    if let Some(token) = &auth.security_token {
        credentials = credentials.with_security_token(token.clone());
    }
    Ok(OssClient::new(http, credentials, EndpointConfig::new(host)))
}

fn client_factory(auth: &Auth) -> ClientFactory {
    let auth = auth.clone();
    Arc::new(move || build_client(&auth).expect("build oss client"))
}

fn manager(app: &AppHandle) -> Arc<TransferManager> {
    app.state::<Arc<TransferManager>>().inner().clone()
}

fn task_id(args: &[Value]) -> Result<String, AppError> {
    args.iter()
        .find_map(Value::as_str)
        .map(str::to_string)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidArg("taskId is required".to_string()))
}

fn find_options(args: &[Value]) -> Option<Value> {
    args.iter()
        .find(|value| value.get("to").is_some() && value.get("from").is_some())
        .cloned()
}

#[tauri::command]
pub async fn transfer_create_upload(app: AppHandle, args: Vec<Value>) -> Envelope<Value> {
    let auth = match parse_auth(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let options = match find_options(&args) {
        Some(value) => value,
        None => {
            return fail(&AppError::InvalidArg(
                "options with from/to is required".to_string(),
            ))
        }
    };
    let bucket = text(&options["to"], "bucket");
    let key = options["to"]
        .get("key")
        .and_then(Value::as_str)
        .map(str::to_string);
    let file_path = text(&options["from"], "path");
    let (Some(bucket), Some(key), Some(file_path)) = (bucket, key, file_path) else {
        return fail(&AppError::InvalidArg(
            "upload requires from.path and to.bucket/key".to_string(),
        ));
    };
    let mut opts = UploadOptions::new(&bucket, &key, &file_path);
    if let Some(crc) = options.get("hashCrc64ecma").and_then(Value::as_str) {
        opts.expected_crc64 = Some(crc.to_string());
    }
    let id = manager(&app).create_upload(
        client_factory(&auth),
        opts,
        options["from"].clone(),
        options["to"].clone(),
    );
    let _ = manager(&app).set_account(&id, &auth.access_key_id);
    Envelope::ok(json!({ "taskId": id }))
}

#[tauri::command]
pub async fn transfer_create_download(app: AppHandle, args: Vec<Value>) -> Envelope<Value> {
    let auth = match parse_auth(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let options = match find_options(&args) {
        Some(value) => value,
        None => {
            return fail(&AppError::InvalidArg(
                "options with from/to is required".to_string(),
            ))
        }
    };
    let bucket = text(&options["from"], "bucket");
    let key = options["from"]
        .get("key")
        .and_then(Value::as_str)
        .map(str::to_string);
    let save_path = text(&options["to"], "path");
    let (Some(bucket), Some(key), Some(save_path)) = (bucket, key, save_path) else {
        return fail(&AppError::InvalidArg(
            "download requires from.bucket/key and to.path".to_string(),
        ));
    };
    let id = manager(&app).create_download(
        client_factory(&auth),
        DownloadOptions::new(&bucket, &key, &save_path),
        options["from"].clone(),
        options["to"].clone(),
    );
    let _ = manager(&app).set_account(&id, &auth.access_key_id);
    Envelope::ok(json!({ "taskId": id }))
}

#[tauri::command]
pub async fn transfer_pause(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let id = match task_id(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match manager(&app).pause(&id) {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_resume(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let id = match task_id(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match manager(&app).resume(&id) {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_cancel(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let id = match task_id(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match manager(&app).cancel(&id) {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_retry(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let id = match task_id(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match manager(&app).retry(&id) {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_clear(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let id = match task_id(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match manager(&app).clear(&id) {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_clear_failed(app: AppHandle) -> Envelope<usize> {
    Envelope::ok(manager(&app).clear_failed())
}

#[tauri::command]
pub async fn transfer_get_tasks(app: AppHandle) -> Envelope<Vec<TaskSnapshot>> {
    Envelope::ok(manager(&app).get_tasks())
}

#[tauri::command]
pub async fn transfer_error_detail(app: AppHandle, args: Vec<Value>) -> Envelope<Value> {
    let id = match task_id(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match manager(&app).error_detail(&id) {
        Ok(value) => Envelope::ok(value),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_scan_folder(args: Vec<Value>) -> Envelope<Vec<ScanEntry>> {
    let path = match args.iter().find_map(Value::as_str) {
        Some(value) => value.to_string(),
        None => return fail(&AppError::InvalidArg("localPath is required".to_string())),
    };
    match scan_folder(&path) {
        Ok(entries) => Envelope::ok(entries),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn transfer_ensure_dirs(args: Vec<Value>) -> Envelope<Vec<String>> {
    let paths: Vec<String> = args
        .iter()
        .find(|value| value.is_array())
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Envelope::ok(ensure_dirs(&paths))
}

#[tauri::command]
pub async fn transfer_subscribe() -> Envelope<String> {
    Envelope::ok("transfer-progress".to_string())
}

#[tauri::command]
pub async fn transfer_unsubscribe() -> Envelope<()> {
    Envelope::ok(())
}
