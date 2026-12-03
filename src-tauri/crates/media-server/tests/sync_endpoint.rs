use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use media_server::sync_endpoint::{router, SyncHandler, SyncState, SYNC_WHITELIST};
use osb_core::AppError;
use serde_json::{json, Value};
use tower::ServiceExt;

const TOKEN: &str = "fixture-token";

async fn call(token: Option<&str>, origin: Option<&str>, path: &str) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json");
    if let Some(value) = token {
        builder = builder.header("x-oss-token", value);
    }
    if let Some(value) = origin {
        builder = builder.header("origin", value);
    }
    let request = builder.body(Body::from("{}")).unwrap();
    let response = router(SyncState::new(TOKEN))
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body)
}

#[tokio::test]
async fn whitelisted_endpoints_return_envelope() {
    assert_eq!(SYNC_WHITELIST.len(), 8);
    for (domain, method) in SYNC_WHITELIST {
        let path = format!("/sync/{domain}/{method}");
        for origin in [
            "tauri://localhost",
            "http://tauri.localhost",
            "https://tauri.localhost",
        ] {
            let (status, body) = call(Some(TOKEN), Some(origin), &path).await;
            assert_eq!(status, StatusCode::OK, "{path} @ {origin}");
            assert_eq!(body["ok"], false);
            assert_eq!(body["code"], "UNAVAILABLE");
            assert!(body["message"].as_str().unwrap_or("").contains(domain));
        }
    }
}

#[tokio::test]
async fn missing_or_wrong_token_is_forbidden() {
    let (status, body) = call(None, Some("tauri://localhost"), "/sync/digest/sha256Hex").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "NO_PERMISSION");

    let (status, body) = call(
        Some("wrong-token"),
        Some("tauri://localhost"),
        "/sync/digest/sha256Hex",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "NO_PERMISSION");
}

#[tokio::test]
async fn origin_must_be_tauri_origin() {
    let (status, _) = call(Some(TOKEN), None, "/sync/digest/sha256Hex").await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        Some(TOKEN),
        Some("http://evil.example"),
        "/sync/digest/sha256Hex",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = call(
        Some(TOKEN),
        Some("tauri://localhost"),
        "/sync/digest/sha256Hex",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn non_whitelisted_methods_are_forbidden() {
    let (status, body) = call(
        Some(TOKEN),
        Some("tauri://localhost"),
        "/sync/oss/listFiles",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "NO_PERMISSION");

    let (status, _) = call(
        Some(TOKEN),
        Some("tauri://localhost"),
        "/sync/credentials/unknown",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

struct EchoHandler;

impl SyncHandler for EchoHandler {
    fn handle(&self, domain: &str, method: &str, body: &[u8]) -> Result<Value, AppError> {
        if body.is_empty() {
            return Err(AppError::InvalidArg("empty body".into()));
        }
        Ok(json!({ "domain": domain, "method": method, "input": String::from_utf8_lossy(body) }))
    }
}

#[tokio::test]
async fn handler_result_is_wrapped_in_same_envelope() {
    let state = SyncState::new(TOKEN).with_handler(std::sync::Arc::new(EchoHandler));
    let request = Request::builder()
        .method("POST")
        .uri("/sync/digest/sha256Hex")
        .header("content-type", "application/json")
        .header("x-oss-token", TOKEN)
        .header("origin", "tauri://localhost")
        .body(Body::from("hello"))
        .unwrap();
    let response = router(state).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["ok"], true);
    assert_eq!(body["data"]["domain"], "digest");
    assert_eq!(body["data"]["input"], "hello");
}
#[tokio::test]
async fn preflight_returns_cors_headers_for_allowed_origin() {
    let request = Request::builder()
        .method("OPTIONS")
        .uri("/sync/credentials/isAvailable")
        .header("origin", "tauri://localhost")
        .header("access-control-request-method", "POST")
        .header(
            "access-control-request-headers",
            "content-type, x-oss-token",
        )
        .body(Body::empty())
        .unwrap();
    let response = router(SyncState::new(TOKEN))
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        response
            .headers()
            .get("access-control-allow-origin")
            .unwrap(),
        "tauri://localhost"
    );
    assert!(response
        .headers()
        .get("access-control-allow-methods")
        .is_some());
    assert!(response
        .headers()
        .get("access-control-allow-headers")
        .is_some());
}

#[tokio::test]
async fn success_response_carries_cors_origin() {
    let request = Request::builder()
        .method("POST")
        .uri("/sync/digest/sha256Hex")
        .header("content-type", "application/json")
        .header("x-oss-token", TOKEN)
        .header("origin", "http://tauri.localhost")
        .body(Body::from("{}"))
        .unwrap();
    let response = router(SyncState::new(TOKEN))
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("access-control-allow-origin")
            .unwrap(),
        "http://tauri.localhost"
    );
}

#[tokio::test]
async fn preflight_rejects_unknown_origin_without_cors() {
    let request = Request::builder()
        .method("OPTIONS")
        .uri("/sync/credentials/isAvailable")
        .header("origin", "http://evil.example")
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .unwrap();
    let response = router(SyncState::new(TOKEN))
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(response
        .headers()
        .get("access-control-allow-origin")
        .is_none());
}
