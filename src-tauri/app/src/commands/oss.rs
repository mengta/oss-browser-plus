use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bridge::progress::{ProgressRegistry, ProgressStream};
use osb_core::{AppError, Envelope, ErrEnvelope, FailureItem};
use oss::batch::{BatchItem, BatchProgress};
use oss::bucket::BucketInfo;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use oss::provider::ProviderKind;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

fn fail<T>(error: &AppError) -> Envelope<T> {
    Envelope::Err(ErrEnvelope::from_error(error))
}

#[derive(Debug, Default, Clone)]
struct AccountArgs {
    access_key_id: String,
    access_key_secret: String,
    security_token: Option<String>,
    endpoint: Option<String>,
    region: Option<String>,
    custom_domain: Option<String>,
    request_payer: bool,
    connect_timeout_ms: u64,
    list_object_num: Option<u32>,
    provider: ProviderKind,
    accelerate: bool,
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
}

/// 从登录 payload 的 `eptpl`（端点模板）提取具体主机：仅当模板不含 `{region}` 占位时使用。
fn concrete_endpoint(value: &Value) -> Option<String> {
    let template = text_of(value, "eptpl")?;
    if template.contains("{region}") {
        return None;
    }
    let host = template
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

fn pick_account(args: &[Value]) -> Result<AccountArgs, AppError> {
    let value = args
        .iter()
        .rev()
        .find(|item| {
            item.get("accessKeyId").is_some()
                || item.get("accessKeySecret").is_some()
                || (item.get("id").is_some() && item.get("secret").is_some())
        })
        .ok_or_else(|| AppError::InvalidArg("accessKeyId is required".to_string()))?;

    // 兼容渲染层登录 payload 的 `id/secret` 与标准 `accessKeyId/accessKeySecret` 两种字段名。
    let access_key_id = text_of(value, "accessKeyId")
        .or_else(|| text_of(value, "id"))
        .ok_or_else(|| AppError::InvalidArg("accessKeyId is required".to_string()))?;
    let mut access_key_secret = text_of(value, "accessKeySecret")
        .or_else(|| text_of(value, "secret"))
        .ok_or_else(|| AppError::InvalidArg("accessKeySecret is required".to_string()))?;
    if access_key_secret.is_empty() {
        access_key_secret = String::new();
    }

    let request_payer = value
        .get("requestPayer")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| {
            value
                .get("requestpaystatus")
                .and_then(Value::as_str)
                .map(|status| status.eq_ignore_ascii_case("YES"))
                .unwrap_or(false)
        });

    let connect_timeout_ms = value
        .get("connectTimeout")
        .and_then(Value::as_u64)
        .unwrap_or(60_000)
        .max(1);

    let provider = ProviderKind::from_id(
        text_of(value, "provider")
            .as_deref()
            .unwrap_or("aliyun_oss"),
    )?;

    let accelerate = value
        .get("accelerate")
        .map(|flag| match flag {
            Value::Bool(flag) => *flag,
            Value::String(text) => {
                text.eq_ignore_ascii_case("YES") || text.eq_ignore_ascii_case("true")
            }
            _ => false,
        })
        .unwrap_or(false);

    Ok(AccountArgs {
        access_key_id,
        access_key_secret,
        security_token: text_of(value, "securityToken").or_else(|| text_of(value, "stoken")),
        endpoint: text_of(value, "endpoint").or_else(|| concrete_endpoint(value)),
        region: text_of(value, "region"),
        custom_domain: text_of(value, "customDomain").or_else(|| text_of(value, "custom_domain")),
        request_payer,
        connect_timeout_ms,
        list_object_num: value
            .get("listObjectNum")
            .and_then(Value::as_u64)
            .map(|count| count as u32),
        provider,
        accelerate,
    })
}

fn region_endpoint(provider: ProviderKind, region: &str) -> String {
    provider.region_endpoint(region)
}

fn is_local_host(host: &str) -> bool {
    let bare = host
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_ascii_lowercase();
    let host_part = bare.split(':').next().unwrap_or("");
    host_part == "localhost"
        || host_part == "0.0.0.0"
        || host_part == "::1"
        || host_part == "[::1]"
        || host_part.starts_with("127.")
}

fn endpoint_for(account: &AccountArgs) -> EndpointConfig {
    let provider = account.provider;
    let fallback = account
        .region
        .as_deref()
        .map(|region| region_endpoint(provider, region))
        .unwrap_or_else(|| provider.control_endpoint(provider.default_region()));
    let raw = account
        .endpoint
        .clone()
        .filter(|value| !is_local_host(value))
        .unwrap_or(fallback);
    let host = raw
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();

    let region = account
        .region
        .clone()
        .or_else(|| provider.region_from_endpoint(&host));

    let mut config = EndpointConfig::new(host)
        .with_provider(provider)
        .with_accelerate(account.accelerate);
    if let Some(region) = region {
        config = config.with_region(region);
    }
    if let Some(domain) = &account.custom_domain {
        if !is_local_host(domain) {
            config = config.with_custom_domain(domain.clone());
        }
    }
    config
}

fn validate_account(account: &AccountArgs) -> Result<(), AppError> {
    let capabilities = account.provider.capabilities();
    if account.request_payer && !capabilities.request_payer {
        return Err(AppError::Unsupported(
            "request payer is not supported by this provider".to_string(),
        ));
    }
    if account.accelerate && !capabilities.transfer_accelerate {
        return Err(AppError::Unsupported(
            "transfer acceleration is not supported by this provider".to_string(),
        ));
    }
    if account.custom_domain.is_some() && !capabilities.custom_domain {
        return Err(AppError::Unsupported(
            "custom domain is not supported by this provider".to_string(),
        ));
    }
    if !account.provider.is_aliyun() && account.region.is_none() && account.endpoint.is_none() {
        return Err(AppError::InvalidArg(
            "region is required for this provider".to_string(),
        ));
    }
    Ok(())
}

fn validate_s3_accelerate(account: &AccountArgs, bucket: &str) -> Result<(), AppError> {
    if account.provider == ProviderKind::AwsS3 && account.accelerate && bucket.contains('.') {
        return Err(AppError::InvalidArg(
            "S3 transfer acceleration does not support bucket names containing '.'".to_string(),
        ));
    }
    Ok(())
}

fn build_client(account: &AccountArgs) -> Result<OssClient, AppError> {
    validate_account(account)?;
    let http = HttpClient::new(HttpConfig {
        connect_timeout: std::time::Duration::from_millis(account.connect_timeout_ms),
        request_timeout: std::time::Duration::from_secs(30),
        retry_times: 2,
        request_payer: account.request_payer,
    })?;
    let mut credentials = OssCredentials::new(
        account.access_key_id.clone(),
        account.access_key_secret.clone(),
    );
    if let Some(token) = &account.security_token {
        credentials = credentials.with_security_token(token.clone());
    }
    Ok(OssClient::with_provider(
        http,
        credentials,
        endpoint_for(account),
        account.provider,
    ))
}

#[tauri::command]
pub async fn oss_list_all_buckets(args: Vec<Value>) -> Envelope<Vec<BucketInfo>> {
    let account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };

    match client.list_all_buckets().await {
        Ok(result) if result.restricted => Envelope::Err(ErrEnvelope::new(
            "AccessDenied",
            result
                .restricted_message
                .unwrap_or_else(|| "list buckets is denied".to_string()),
        )),
        Ok(result) => Envelope::ok(result.buckets),
        Err(error) => fail(&error),
    }
}
fn string_args(args: &[Value]) -> Vec<String> {
    args.iter()
        .filter_map(|value| value.as_str().map(str::to_string))
        .collect()
}

#[tauri::command]
pub async fn oss_list_files(args: Vec<Value>) -> Envelope<Value> {
    let mut account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let region = strings.first().cloned().unwrap_or_default();
    let bucket = match strings
        .get(1)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => value.to_string(),
        None => return fail(&AppError::InvalidArg("bucket is required".to_string())),
    };
    if let Err(error) = validate_s3_accelerate(&account, &bucket) {
        return fail(&error);
    }
    let prefix = strings.get(2).cloned().unwrap_or_default();
    let marker = strings.get(3).cloned().unwrap_or_default();

    if account.region.is_none() && !region.is_empty() {
        account.region = Some(region);
    }
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let max_keys = account
        .list_object_num
        .unwrap_or(oss::list::DEFAULT_MAX_KEYS);

    match client.list_files(&bucket, &prefix, &marker, max_keys).await {
        Ok(result) => Envelope::ok(json!({
            "data": result.items,
            "marker": result.marker,
            "truncated": result.truncated
        })),
        Err(error) => fail(&error),
    }
}
fn prepare_bucket_key(args: &[Value]) -> Result<(AccountArgs, String, String), AppError> {
    let mut account = pick_account(args)?;
    let strings = string_args(args);
    let region = strings.first().cloned().unwrap_or_default();
    let bucket = strings
        .get(1)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidArg("bucket is required".to_string()))?
        .to_string();
    let key = strings.get(2).cloned().unwrap_or_default();
    if key.trim().is_empty() {
        return Err(AppError::InvalidArg("key is required".to_string()));
    }
    if account.region.is_none() && !region.is_empty() {
        account.region = Some(region);
    }
    validate_s3_accelerate(&account, &bucket)?;
    Ok((account, bucket, key))
}

fn meta_envelope(
    provider: ProviderKind,
    meta: oss::probe::ObjectMeta,
    headers: std::collections::BTreeMap<String, String>,
) -> Value {
    let mut metadata = serde_json::Map::new();
    let meta_prefix = provider.meta_prefix();
    for (name, value) in &headers {
        if let Some(suffix) = name.strip_prefix(meta_prefix) {
            metadata.insert(suffix.to_string(), Value::String(value.clone()));
        }
    }
    json!({
        "ContentType": headers.get("content-type").cloned(),
        "CacheControl": headers.get("cache-control").cloned(),
        "ContentDisposition": headers.get("content-disposition").cloned(),
        "ContentEncoding": headers.get("content-encoding").cloned(),
        "ContentLanguage": headers.get("content-language").cloned(),
        "Expires": headers.get("expires").cloned(),
        "Metadata": Value::Object(metadata),
        "Restore": provider
            .restore_header()
            .and_then(|name| headers.get(name).cloned()),
        "StorageClass": meta.storage_class,
        "ContentLength": meta.content_length,
        "LastModified": meta.last_modified,
        "ETag": meta.etag,
        "bucket": meta.bucket,
        "path": meta.key
    })
}

async fn load_meta(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.head_object_detail(&bucket, &key).await {
        Ok((meta, headers)) => Envelope::ok(meta_envelope(account.provider, meta, headers)),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_get_meta(args: Vec<Value>) -> Envelope<Value> {
    load_meta(args).await
}

#[tauri::command]
pub async fn oss_get_file_info(args: Vec<Value>) -> Envelope<Value> {
    load_meta(args).await
}
#[tauri::command]
pub async fn oss_create_folder(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.create_folder(&bucket, &key).await {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}
fn prepare_bucket_only(args: &[Value]) -> Result<(AccountArgs, String), AppError> {
    let mut account = pick_account(args)?;
    let strings = string_args(args);
    let region = strings.first().cloned().unwrap_or_default();
    let bucket = strings
        .get(1)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidArg("bucket is required".to_string()))?
        .to_string();
    if account.region.is_none() && !region.is_empty() {
        account.region = Some(region);
    }
    validate_s3_accelerate(&account, &bucket)?;
    Ok((account, bucket))
}

fn acl_arg(args: &[Value], index: usize) -> Result<String, AppError> {
    string_args(args)
        .get(index)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidArg("acl is required".to_string()))
}

#[tauri::command]
pub async fn oss_get_bucket_acl(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket) = match prepare_bucket_only(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.get_bucket_acl(&bucket).await {
        Ok(acl) => Envelope::ok(json!({ "acl": acl })),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_update_bucket_acl(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket) = match prepare_bucket_only(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let acl = match acl_arg(&args, 2) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.update_bucket_acl(&bucket, &acl).await {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_get_acl(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.get_object_acl(&bucket, &key).await {
        Ok(acl) => Envelope::ok(json!({ "acl": acl })),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_update_acl(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let acl = match acl_arg(&args, 3) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.update_object_acl(&bucket, &key, &acl).await {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}
#[derive(Debug, Default)]
pub struct BatchControl {
    pub stop_copy: Arc<AtomicBool>,
    pub stop_delete: Arc<AtomicBool>,
    pub progress: Arc<ProgressRegistry>,
}

static PROGRESS_SEQ: AtomicU64 = AtomicU64::new(0);

fn local_progress_id() -> String {
    let seq = PROGRESS_SEQ.fetch_add(1, Ordering::SeqCst);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0);
    format!("ossop-{millis}-{seq}")
}

fn progress_id(args: &[Value]) -> String {
    args.iter()
        .rev()
        .find_map(|value| {
            value
                .get("progressId")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(local_progress_id)
}

fn batch_items(args: &[Value]) -> Result<Vec<BatchItem>, AppError> {
    let array = args
        .iter()
        .find(|value| value.is_array())
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::InvalidArg("items is required".to_string()))?;

    let mut items = Vec::new();
    for value in array {
        let path = match text_of(value, "path") {
            Some(path) => path,
            None => continue,
        };
        let name = text_of(value, "name").unwrap_or_else(|| {
            path.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string()
        });
        let is_folder = match value.get("isFolder").and_then(Value::as_bool) {
            Some(flag) => flag,
            None => value
                .get("isFile")
                .and_then(Value::as_bool)
                .map(|flag| !flag)
                .unwrap_or_else(|| path.ends_with('/')),
        };
        let mut item = BatchItem::new(path, name, is_folder);
        if let Some(bucket) = text_of(value, "bucket") {
            item = item.with_bucket(bucket);
        }
        items.push(item);
    }
    Ok(items)
}

fn copy_target(args: &[Value]) -> Result<(String, String), AppError> {
    let target = args
        .iter()
        .filter(|value| value.is_object())
        .filter(|value| value.get("accessKeyId").is_none() && value.get("progressId").is_none())
        .find(|value| value.get("bucket").is_some())
        .ok_or_else(|| AppError::InvalidArg("target bucket is required".to_string()))?;
    let bucket = text_of(target, "bucket")
        .ok_or_else(|| AppError::InvalidArg("target bucket is required".to_string()))?;
    Ok((bucket, text_of(target, "key").unwrap_or_default()))
}

fn emit_progress(app: &AppHandle, stream: &ProgressStream, progress: &BatchProgress) {
    if let Some(payload) = stream.payload(progress.current, progress.total, progress.error_count) {
        let _ = app.emit("oss:progress", payload);
    }
}

fn partial_failures(failures: Vec<FailureItem>) -> Envelope<Vec<FailureItem>> {
    if failures.is_empty() {
        return Envelope::ok(failures);
    }
    Envelope::Err(
        ErrEnvelope::new(
            "PARTIAL_FAILURE",
            format!("{} item(s) failed", failures.len()),
        )
        .with_failures(failures),
    )
}

#[tauri::command]
pub async fn oss_delete_files(app: AppHandle, args: Vec<Value>) -> Envelope<Vec<FailureItem>> {
    let (account, bucket) = match prepare_bucket_only(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let items = match batch_items(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };

    let (stop, stream, registry) = {
        let control = app.state::<BatchControl>();
        control.stop_delete.store(false, Ordering::SeqCst);
        (
            control.stop_delete.clone(),
            control.progress.start(progress_id(&args)),
            control.progress.clone(),
        )
    };

    let mut progress = BatchProgress::new();
    let mut notify = |snapshot: &BatchProgress| emit_progress(&app, &stream, snapshot);
    let failures = client
        .delete_files(&bucket, &items, stop.as_ref(), &mut progress, &mut notify)
        .await;
    registry.close(&stream);
    partial_failures(failures)
}

#[tauri::command]
pub async fn oss_copy_files(app: AppHandle, args: Vec<Value>) -> Envelope<Vec<FailureItem>> {
    let mut account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let region = strings.first().cloned().unwrap_or_default();
    if account.region.is_none() && !region.is_empty() {
        account.region = Some(region);
    }
    let items = match batch_items(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let (target_bucket, target_key) = match copy_target(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let remove_after_copy = args.iter().find_map(Value::as_bool).unwrap_or(false);
    let rename_key = strings.get(1).cloned().unwrap_or_default();
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };

    let (stop, stream, registry) = {
        let control = app.state::<BatchControl>();
        control.stop_copy.store(false, Ordering::SeqCst);
        (
            control.stop_copy.clone(),
            control.progress.start(progress_id(&args)),
            control.progress.clone(),
        )
    };

    let mut progress = BatchProgress::new();
    let mut notify = |snapshot: &BatchProgress| emit_progress(&app, &stream, snapshot);
    let result = client
        .copy_files(
            &items,
            &target_bucket,
            &target_key,
            remove_after_copy,
            &rename_key,
            stop.as_ref(),
            &mut progress,
            &mut notify,
        )
        .await;
    registry.close(&stream);
    match result {
        Ok(failures) => Envelope::ok(failures),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_move_file(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket, old_key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let new_key = match strings.get(3).map(|value| value.trim()) {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => return fail(&AppError::InvalidArg("newKey is required".to_string())),
    };
    let is_copy = args.iter().find_map(Value::as_bool).unwrap_or(false);
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.move_file(&bucket, &old_key, &new_key, is_copy).await {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_delete_multi_files(args: Vec<Value>) -> Envelope<Vec<FailureItem>> {
    let mut account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let bucket = match strings
        .first()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => value.to_string(),
        None => return fail(&AppError::InvalidArg("bucket is required".to_string())),
    };
    if account.region.is_none() {
        account.region = strings.get(1).cloned();
    }
    let keys: Vec<String> = args
        .iter()
        .find(|value| value.is_array())
        .and_then(Value::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.delete_multi_files(&bucket, &keys).await {
        Ok(failures) => Envelope::ok(failures),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_delete_folder(app: AppHandle, args: Vec<Value>) -> Envelope<Vec<FailureItem>> {
    let mut account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let bucket = match strings
        .first()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => value.to_string(),
        None => return fail(&AppError::InvalidArg("bucket is required".to_string())),
    };
    let prefix = match strings.get(1).map(|value| value.trim()) {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => return fail(&AppError::InvalidArg("prefix is required".to_string())),
    };
    if account.region.is_none() {
        account.region = strings.get(2).cloned();
    }
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };

    let (stop, stream, registry) = {
        let control = app.state::<BatchControl>();
        control.stop_delete.store(false, Ordering::SeqCst);
        (
            control.stop_delete.clone(),
            control.progress.start(progress_id(&args)),
            control.progress.clone(),
        )
    };

    let mut progress = BatchProgress::new();
    let mut notify = |snapshot: &BatchProgress| emit_progress(&app, &stream, snapshot);
    let result = client
        .delete_folder(&bucket, &prefix, stop.as_ref(), &mut progress, &mut notify)
        .await;
    registry.close(&stream);
    match result {
        Ok(failures) => partial_failures(failures),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub fn oss_stop_copy_files(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let _ = args;
    app.state::<BatchControl>()
        .stop_copy
        .store(true, Ordering::SeqCst);
    Envelope::ok(())
}

#[tauri::command]
pub fn oss_stop_delete_files(app: AppHandle, args: Vec<Value>) -> Envelope<()> {
    let _ = args;
    app.state::<BatchControl>()
        .stop_delete
        .store(true, Ordering::SeqCst);
    Envelope::ok(())
}
fn prepare_bucket_prefix(args: &[Value]) -> Result<(AccountArgs, String, String), AppError> {
    let mut account = pick_account(args)?;
    let strings = string_args(args);
    let region = strings.first().cloned().unwrap_or_default();
    let bucket = strings
        .get(1)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidArg("bucket is required".to_string()))?
        .to_string();
    let prefix = strings.get(2).cloned().unwrap_or_default();
    if account.region.is_none() && !region.is_empty() {
        account.region = Some(region);
    }
    validate_s3_accelerate(&account, &bucket)?;
    Ok((account, bucket, prefix))
}

#[tauri::command]
pub async fn oss_check_file_exists(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.check_file_exists(&bucket, &key).await {
        Ok(data) => Envelope::ok(data),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_check_folder_exists(args: Vec<Value>) -> Envelope<bool> {
    let (account, bucket, prefix) = match prepare_bucket_prefix(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.check_folder_exists(&bucket, &prefix).await {
        Ok(exists) => Envelope::ok(exists),
        Err(error) => fail(&error),
    }
}
#[tauri::command]
pub async fn oss_get_content(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.get_content(&bucket, &key).await {
        Ok(data) => Envelope::ok(data),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_save_content(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let Some(content) = strings.get(3).cloned() else {
        return fail(&AppError::InvalidArg("content is required".to_string()));
    };
    let is_code_save = args.iter().find_map(Value::as_bool).unwrap_or(false);
    // 第 6 参（可选）：编辑时记录的云端基准 ETag，用于 If-Match 条件写；
    // 未传或为空时退化为保存时刻 HEAD 的 ETag（保持既有调用兼容）。
    let expected_etag = strings
        .get(4)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client
        .save_content(
            &bucket,
            &key,
            &content,
            is_code_save,
            expected_etag.as_deref(),
        )
        .await
    {
        Ok(data) => Envelope::ok(data),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_save_object_as(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let strings = string_args(&args);
    let Some(content) = strings.get(3).cloned() else {
        return fail(&AppError::InvalidArg("content is required".to_string()));
    };
    // 第 6 参（可选）：{ contentType?:string, overwrite?:boolean }
    let options = args.get(5).and_then(Value::as_object).cloned();
    let content_type = options
        .as_ref()
        .and_then(|o| o.get("contentType"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let overwrite = options
        .as_ref()
        .and_then(|o| o.get("overwrite"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client
        .save_object_as(&bucket, &key, &content, content_type.as_deref(), overwrite)
        .await
    {
        Ok(data) => Envelope::ok(data),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_get_image_base64_url(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.get_image_base64_url(&bucket, &key).await {
        Ok(data) => Envelope::ok(data),
        Err(error) => fail(&error),
    }
}
#[tauri::command]
pub async fn oss_list_all_uploads(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket) = match prepare_bucket_only(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.list_all_uploads(&bucket).await {
        Ok(uploads) => Envelope::ok(Value::Array(uploads)),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_abort_all_uploads(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket) = match prepare_bucket_only(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };

    let targets: Vec<(String, String)> = args
        .iter()
        .find(|value| value.is_array())
        .and_then(Value::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(|item| {
                    let key = item
                        .get("name")
                        .and_then(Value::as_str)
                        .or_else(|| item.get("key").and_then(Value::as_str))?;
                    let upload_id = item.get("uploadId").and_then(Value::as_str)?;
                    Some((key.to_string(), upload_id.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    let failures = if targets.is_empty() {
        match client.abort_all_uploads(&bucket).await {
            Ok(failures) => failures,
            Err(error) => return fail(&error),
        }
    } else {
        client.abort_uploads(&bucket, &targets).await
    };

    if failures.is_empty() {
        return Envelope::ok(());
    }
    Envelope::Err(
        ErrEnvelope::new(
            "PARTIAL_FAILURE",
            format!("{} upload(s) failed", failures.len()),
        )
        .with_failures(failures),
    )
}

fn signature_url_impl(args: &[Value], with_process: bool) -> Envelope<String> {
    let (account, bucket, key) = match prepare_bucket_key(args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let seconds = args
        .iter()
        .find_map(Value::as_u64)
        .unwrap_or(oss::sign::DEFAULT_EXPIRES_SECONDS);
    let process = if with_process {
        string_args(args).get(3).cloned()
    } else {
        None
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = client.for_bucket(&bucket);
    match client.signature_url(&key, seconds, process.as_deref()) {
        Ok(url) => Envelope::ok(url),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_signature_url(args: Vec<Value>) -> Envelope<String> {
    signature_url_impl(&args, false)
}

#[tauri::command]
pub async fn oss_signature_url2(args: Vec<Value>) -> Envelope<String> {
    signature_url_impl(&args, true)
}
#[tauri::command]
pub async fn oss_list_all_files(args: Vec<Value>) -> Envelope<Vec<oss::search::SearchItem>> {
    let (account, bucket, prefix) = match prepare_bucket_prefix(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let folder_only = args.iter().find_map(Value::as_bool).unwrap_or(false);
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.list_all_files(&bucket, &prefix, folder_only).await {
        Ok(items) => Envelope::ok(items),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_load_object_symlink_meta(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.get_symlink(&bucket, &key).await {
        Ok(target) => Envelope::ok(json!({ "targetName": target })),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_put_object_symlink_meta(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket, symlink_key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let target = match string_args(&args).get(3).cloned() {
        Some(value) if !value.trim().is_empty() => value,
        _ => {
            return fail(&AppError::InvalidArg(
                "symlink target is required".to_string(),
            ))
        }
    };
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.put_symlink(&bucket, &symlink_key, &target).await {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_load_storage_status(args: Vec<Value>) -> Envelope<Value> {
    let (account, bucket) = match prepare_bucket_only(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let mut items = args
        .iter()
        .find(|value| value.is_array())
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.load_storage_status(&bucket, &mut items).await {
        Ok(()) => Envelope::ok(Value::Array(items)),
        Err(error) => fail(&error),
    }
}

fn domain_bucket(args: &[Value]) -> Result<String, AppError> {
    string_args(args)
        .first()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::InvalidArg("bucket is required".to_string()))
}

#[tauri::command]
pub async fn oss_list_all_custom_domains(args: Vec<Value>) -> Envelope<Vec<String>> {
    let account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let bucket = match domain_bucket(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    if !account.provider.capabilities().custom_domain {
        return fail(&AppError::Unsupported(
            "custom domain is not supported by this provider".to_string(),
        ));
    }
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.list_all_custom_domains(&bucket).await {
        Ok(domains) => Envelope::ok(domains),
        Err(error) => fail(&error),
    }
}

#[tauri::command]
pub async fn oss_list_usable_accelarate_domains(args: Vec<Value>) -> Envelope<Vec<String>> {
    let account = match pick_account(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let bucket = match domain_bucket(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    if !account.provider.capabilities().transfer_accelerate {
        return fail(&AppError::Unsupported(
            "transfer acceleration is not supported by this provider".to_string(),
        ));
    }
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    Envelope::ok(client.list_usable_accelerate_domains(&bucket).await)
}

#[tauri::command]
pub async fn oss_restore_file(args: Vec<Value>) -> Envelope<()> {
    let (account, bucket, key) = match prepare_bucket_key(&args) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    let days = args
        .iter()
        .filter_map(Value::as_u64)
        .next()
        .unwrap_or(oss::restore::DEFAULT_RESTORE_DAYS as u64) as u32;
    let client = match build_client(&account) {
        Ok(value) => value,
        Err(error) => return fail(&error),
    };
    match client.restore_file(&bucket, &key, days).await {
        Ok(()) => Envelope::ok(()),
        Err(error) => fail(&error),
    }
}

#[cfg(test)]
mod pick_account_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_id_secret_alias() {
        let args = vec![json!({"id":"AK","secret":"SK","region":"oss-cn-hangzhou","stoken":"T"})];
        let account = pick_account(&args).unwrap();
        assert_eq!(account.access_key_id, "AK");
        assert_eq!(account.access_key_secret, "SK");
        assert_eq!(account.security_token.as_deref(), Some("T"));
    }

    #[test]
    fn accepts_access_key_id_form() {
        let args = vec![json!({"accessKeyId":"AK2","accessKeySecret":"SK2"})];
        let account = pick_account(&args).unwrap();
        assert_eq!(account.access_key_id, "AK2");
        assert_eq!(account.access_key_secret, "SK2");
    }

    #[test]
    fn missing_credentials_errors() {
        let args = vec![json!({"region":"oss-cn-hangzhou"})];
        assert_eq!(pick_account(&args).unwrap_err().code(), "INVALID_ARG");
    }

    #[test]
    fn provider_defaults_to_aliyun() {
        let args = vec![json!({"id":"AK","secret":"SK"})];
        let account = pick_account(&args).unwrap();
        assert_eq!(account.provider.id(), "aliyun_oss");
        assert!(!account.accelerate);
    }

    #[test]
    fn parses_provider_and_accelerate() {
        let args = vec![json!({
            "id":"AK",
            "secret":"SK",
            "provider":"tencent_cos",
            "accelerate":"YES"
        })];
        let account = pick_account(&args).unwrap();
        assert_eq!(account.provider.id(), "tencent_cos");
        assert!(account.accelerate);
    }

    #[test]
    fn unknown_provider_is_rejected() {
        let args = vec![json!({"id":"AK","secret":"SK","provider":"unknown"})];
        assert_eq!(pick_account(&args).unwrap_err().code(), "INVALID_ARG");
    }

    #[test]
    fn cos_rejects_request_payer_before_request() {
        let args = vec![json!({
            "id":"AK",
            "secret":"SK",
            "provider":"tencent_cos",
            "region":"ap-guangzhou",
            "requestpaystatus":"YES"
        })];
        let account = pick_account(&args).unwrap();
        assert_eq!(
            validate_account(&account).unwrap_err().code(),
            "UNSUPPORTED"
        );
    }

    #[test]
    fn s3_rejects_accelerate_for_dotted_bucket() {
        let args = vec![json!({
            "id":"AK",
            "secret":"SK",
            "provider":"aws_s3",
            "region":"us-east-1",
            "accelerate":true
        })];
        let account = pick_account(&args).unwrap();
        assert_eq!(
            validate_s3_accelerate(&account, "my.bucket")
                .unwrap_err()
                .code(),
            "INVALID_ARG"
        );
    }
}
