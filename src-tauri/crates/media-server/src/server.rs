use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::extract::{Path as RoutePath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use osb_core::PathGuard;
use tokio::net::TcpListener;

use crate::range::parse_range;
use crate::token::{PathToken, TOKEN_QUERY};

pub const PORT_CANDIDATES: [u16; 4] = [7123, 7124, 7125, 7126];
pub const BIND_TIMEOUT: Duration = Duration::from_millis(500);
pub const STATIC_ROUTE: &str = "/static/{*path}";

#[derive(Debug, Clone)]
pub struct StaticState {
    pub root: PathBuf,
    pub token: PathToken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortFailure {
    pub port: u16,
    pub message: String,
}

#[derive(Debug)]
pub struct BoundServer {
    pub port: u16,
    pub listener: TcpListener,
}

pub async fn bind_with_fallback(candidates: &[u16]) -> Result<BoundServer, Vec<PortFailure>> {
    let mut failures = Vec::new();
    for port in candidates {
        let address = SocketAddr::from(([127, 0, 0, 1], *port));
        match tokio::time::timeout(BIND_TIMEOUT, TcpListener::bind(address)).await {
            Ok(Ok(listener)) => {
                return Ok(BoundServer {
                    port: *port,
                    listener,
                })
            }
            Ok(Err(error)) => failures.push(PortFailure {
                port: *port,
                message: error.to_string(),
            }),
            Err(_) => failures.push(PortFailure {
                port: *port,
                message: "bind timeout".to_string(),
            }),
        }
    }
    Err(failures)
}

pub fn router(state: StaticState) -> Router {
    Router::new()
        .route(STATIC_ROUTE, get(serve_static))
        .with_state(state)
}

pub fn router_with_sync(state: StaticState, sync: crate::sync_endpoint::SyncState) -> Router {
    router(state).merge(crate::sync_endpoint::router(sync))
}

pub async fn serve(bound: BoundServer, state: StaticState) -> std::io::Result<()> {
    axum::serve(bound.listener, router(state)).await
}

pub async fn serve_with_sync(
    bound: BoundServer,
    state: StaticState,
    sync: crate::sync_endpoint::SyncState,
) -> std::io::Result<()> {
    axum::serve(bound.listener, router_with_sync(state, sync)).await
}

fn forbidden(reason: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        reason.to_string(),
    )
        .into_response()
}

fn content_type(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "mp4" => "video/mp4",
        "flv" => "video/x-flv",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

async fn serve_static(
    State(state): State<StaticState>,
    RoutePath(path): RoutePath<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if path.split(['/', '\\']).any(|segment| segment == "..") {
        return forbidden("path traversal is rejected");
    }
    let token = query.get(TOKEN_QUERY).cloned().unwrap_or_default();
    if !state.token.verify(&path, &token) {
        return forbidden("invalid static token");
    }

    let relative = Path::new(&path);
    if relative.is_absolute() {
        return forbidden("absolute path is rejected");
    }

    let guard = PathGuard::new(vec![state.root.clone()]);
    let target = match guard.check(&state.root.join(relative).to_string_lossy()) {
        Ok(path) => path,
        Err(_) => return forbidden("path is outside the static root"),
    };

    let data = match tokio::fs::read(&target).await {
        Ok(bytes) => bytes,
        Err(error) => {
            let status = if error.kind() == std::io::ErrorKind::NotFound {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            return (status, error.to_string()).into_response();
        }
    };
    let total = data.len() as u64;

    match parse_range(
        headers
            .get(header::RANGE)
            .and_then(|value| value.to_str().ok()),
        total,
    ) {
        Ok(Some(range)) => {
            let slice = data[range.start as usize..=range.end as usize].to_vec();
            let mut response = Response::new(axum::body::Body::from(slice));
            *response.status_mut() = StatusCode::PARTIAL_CONTENT;
            let headers = response.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(content_type(&target)),
            );
            headers.insert(
                header::CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes {}-{}/{total}", range.start, range.end))
                    .unwrap_or_else(|_| HeaderValue::from_static("bytes 0-0/0")),
            );
            headers.insert(
                header::CONTENT_LENGTH,
                HeaderValue::from_str(&range.len().to_string())
                    .unwrap_or_else(|_| HeaderValue::from_static("0")),
            );
            response
        }
        Ok(None) => {
            let mut response = Response::new(axum::body::Body::from(data));
            *response.status_mut() = StatusCode::OK;
            let headers = response.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(content_type(&target)),
            );
            headers.insert(
                header::CONTENT_LENGTH,
                HeaderValue::from_str(&total.to_string())
                    .unwrap_or_else(|_| HeaderValue::from_static("0")),
            );
            response
        }
        Err(_) => (
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{total}"))],
            "range not satisfiable",
        )
            .into_response(),
    }
}
