use std::path::PathBuf;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use media_server::range::{parse_range, ByteRange, RangeError};
use media_server::server::{bind_with_fallback, router, StaticState, PORT_CANDIDATES};
use media_server::token::PathToken;
use tower::ServiceExt;

fn fixture_root() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let unique = format!(
        "{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    );
    let root = std::env::temp_dir().join(format!("osb-static-fixture-{unique}"));
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("assets/hello.txt"), "A".repeat(200)).unwrap();
    root
}

async fn call(
    state: StaticState,
    uri: &str,
    range: Option<&str>,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().uri(uri);
    if let Some(value) = range {
        builder = builder.header("range", value);
    }
    let request = builder.body(Body::empty()).unwrap();
    let response = router(state).oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, headers, body)
}

async fn hold_free_ports(start: u16, wanted: usize) -> Vec<(u16, tokio::net::TcpListener)> {
    let mut held = Vec::new();
    let mut port = start;
    let mut attempts = 0;
    while held.len() < wanted && attempts < 400 {
        attempts += 1;
        if let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            held.push((port, listener));
        }
        port += 1;
    }
    assert_eq!(held.len(), wanted, "无法找到 {wanted} 个空闲端口");
    held
}

#[test]
fn port_candidates_match_contract() {
    assert_eq!(PORT_CANDIDATES, [7123, 7124, 7125, 7126]);
}

#[tokio::test]
async fn falls_back_to_next_free_port() {
    let start = 19123u16;
    let candidates: Vec<u16> = (start..start + 4).collect();
    let holders = hold_free_ports(start, 3).await;
    let busy: Vec<u16> = holders.iter().map(|(port, _)| *port).collect();

    let bound = bind_with_fallback(&candidates)
        .await
        .expect("应当回退到可用端口");
    assert!(candidates.contains(&bound.port));
    assert!(!busy.contains(&bound.port), "不可复用已占用端口");
}

#[tokio::test]
async fn all_ports_busy_returns_port_errors() {
    let holders = hold_free_ports(19223, 4).await;
    let busy: Vec<u16> = holders.iter().map(|(port, _)| *port).collect();

    let failures = bind_with_fallback(&busy)
        .await
        .expect_err("全部占用时应当失败");
    assert_eq!(failures.len(), 4);
    assert!(failures.iter().all(|failure| busy.contains(&failure.port)));
    assert!(failures.iter().all(|failure| !failure.message.is_empty()));
}

#[tokio::test]
async fn range_request_returns_206_with_100_bytes() {
    let root = fixture_root();
    let token = PathToken::generate();
    let state = StaticState {
        root,
        token: token.clone(),
    };
    let uri = format!(
        "/static/assets/hello.txt?token={}",
        token.issue("assets/hello.txt")
    );

    let (status, headers, body) = call(state, &uri, Some("bytes=0-99")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(headers["content-range"], "bytes 0-99/200");
    assert_eq!(headers["content-length"], "100");
    assert_eq!(body.len(), 100);
}

#[tokio::test]
async fn full_request_returns_full_body_and_content_type() {
    let root = fixture_root();
    let token = PathToken::generate();
    let state = StaticState {
        root,
        token: token.clone(),
    };
    let uri = format!(
        "/static/assets/hello.txt?token={}",
        token.issue("assets/hello.txt")
    );

    let (status, headers, body) = call(state, &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.len(), 200);
    assert_eq!(headers["content-type"], "application/octet-stream");
}

#[tokio::test]
async fn traversal_and_invalid_token_are_forbidden() {
    let root = fixture_root();
    let token = PathToken::generate();
    let state = StaticState {
        root,
        token: token.clone(),
    };

    let (status, _, _) = call(state.clone(), "/static/assets/hello.txt", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let traversal = "../../secret.txt";
    let uri = format!(
        "/static/{}?token={}",
        "../../secret.txt",
        token.issue(traversal)
    );
    let (status, _, _) = call(state.clone(), &uri, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let uri = format!(
        "/static/assets/hello.txt?token={}",
        token.issue("assets/other.txt")
    );
    let (status, _, _) = call(state, &uri, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[test]
fn range_parser_handles_open_and_suffix_forms() {
    assert_eq!(parse_range(None, 200).unwrap(), None);
    assert_eq!(
        parse_range(Some("bytes=0-99"), 200).unwrap(),
        Some(ByteRange { start: 0, end: 99 })
    );
    assert_eq!(
        parse_range(Some("bytes=100-"), 200).unwrap(),
        Some(ByteRange {
            start: 100,
            end: 199
        })
    );
    assert_eq!(
        parse_range(Some("bytes=-50"), 200).unwrap(),
        Some(ByteRange {
            start: 150,
            end: 199
        })
    );
    assert_eq!(
        parse_range(Some("bytes=500-"), 200).unwrap_err(),
        RangeError::Unsatisfiable
    );
    assert_eq!(
        parse_range(Some("items=0-10"), 200).unwrap_err(),
        RangeError::Invalid
    );
}
