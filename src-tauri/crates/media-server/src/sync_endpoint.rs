use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::{Path as RoutePath, State};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    ACCESS_CONTROL_MAX_AGE,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use osb_core::{AppError, Envelope};

pub const TOKEN_HEADER: &str = "x-oss-token";
pub const ORIGIN_HEADER: &str = "origin";

pub const ALLOWED_ORIGINS: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];

pub const SYNC_WHITELIST: &[(&str, &str)] = &[
    ("credentials", "isAvailable"),
    ("credentials", "protect"),
    ("credentials", "release"),
    ("credentials", "aesGcmEncrypt"),
    ("credentials", "aesGcmDecrypt"),
    ("credentials", "legacyCipher"),
    ("credentials", "legacyDecipher"),
    ("digest", "sha256Hex"),
];

pub trait SyncHandler: Send + Sync {
    fn handle(
        &self,
        domain: &str,
        method: &str,
        body: &[u8],
    ) -> Result<serde_json::Value, AppError>;
}

#[derive(Debug, Default)]
pub struct UnavailableHandler;

impl SyncHandler for UnavailableHandler {
    fn handle(
        &self,
        domain: &str,
        method: &str,
        _body: &[u8],
    ) -> Result<serde_json::Value, AppError> {
        Err(AppError::Unavailable(format!(
            "{domain}.{method} is not wired yet"
        )))
    }
}

#[derive(Clone)]
pub struct SyncState {
    token: Arc<String>,
    handler: Arc<dyn SyncHandler>,
}

impl SyncState {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: Arc::new(token.into()),
            handler: Arc::new(UnavailableHandler),
        }
    }

    pub fn with_handler(mut self, handler: Arc<dyn SyncHandler>) -> Self {
        self.handler = handler;
        self
    }

    pub fn token(&self) -> &str {
        self.token.as_str()
    }
}

pub fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let pid = u128::from(std::process::id());
    let stack = (&nanos as *const u128) as u128;
    format!("{:032x}", nanos ^ (pid << 64) ^ stack)
}

pub fn is_whitelisted(domain: &str, method: &str) -> bool {
    SYNC_WHITELIST
        .iter()
        .any(|(entry_domain, entry_method)| *entry_domain == domain && *entry_method == method)
}

pub fn check_token(state: &SyncState, headers: &HeaderMap) -> Result<(), AppError> {
    let provided = headers
        .get(TOKEN_HEADER)
        .and_then(|value| value.to_str().ok());
    match provided {
        Some(token) if token == state.token() => Ok(()),
        _ => Err(AppError::NoPermission("invalid sync token".into())),
    }
}

pub fn check_origin(headers: &HeaderMap) -> Result<(), AppError> {
    let origin = headers
        .get(ORIGIN_HEADER)
        .and_then(|value| value.to_str().ok());
    match origin {
        Some(value) if ALLOWED_ORIGINS.contains(&value) => Ok(()),
        _ => Err(AppError::NoPermission("origin is not allowed".into())),
    }
}

pub fn check_whitelist(domain: &str, method: &str) -> Result<(), AppError> {
    if is_whitelisted(domain, method) {
        Ok(())
    } else {
        Err(AppError::NoPermission(format!(
            "{domain}.{method} is not a sync endpoint"
        )))
    }
}

pub fn router(state: SyncState) -> Router {
    Router::new()
        .route(
            "/sync/{domain}/{method}",
            post(handle_sync).options(handle_preflight),
        )
        .with_state(state)
}

fn allowed_origin(headers: &HeaderMap) -> Option<String> {
    headers
        .get(ORIGIN_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| ALLOWED_ORIGINS.contains(value))
        .map(str::to_string)
}

fn with_cors(mut response: Response, origin: Option<&str>) -> Response {
    if let Some(origin) = origin.and_then(|value| HeaderValue::from_str(value).ok()) {
        let headers = response.headers_mut();
        headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.insert(
            ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("POST, OPTIONS"),
        );
        headers.insert(
            ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("content-type, x-oss-token"),
        );
        headers.insert(ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
    }
    response
}

async fn handle_preflight(headers: HeaderMap) -> Response {
    match allowed_origin(&headers) {
        Some(origin) => with_cors(StatusCode::NO_CONTENT.into_response(), Some(&origin)),
        None => StatusCode::FORBIDDEN.into_response(),
    }
}

async fn handle_sync(
    State(state): State<SyncState>,
    RoutePath((domain, method)): RoutePath<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let origin = allowed_origin(&headers);

    if let Err(error) = check_token(&state, &headers) {
        return with_cors(forbidden(&error), origin.as_deref());
    }
    if let Err(error) = check_origin(&headers) {
        return with_cors(forbidden(&error), origin.as_deref());
    }
    if let Err(error) = check_whitelist(&domain, &method) {
        return with_cors(forbidden(&error), origin.as_deref());
    }

    let response = match state.handler.handle(&domain, &method, &body) {
        Ok(value) => Json(Envelope::ok(value)).into_response(),
        Err(error) => Json(Envelope::<()>::from_error(&error)).into_response(),
    };
    with_cors(response, origin.as_deref())
}

fn forbidden(error: &AppError) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(Envelope::<()>::from_error(error)),
    )
        .into_response()
}
