use std::collections::BTreeMap;
use std::time::Duration;

use httpmock::prelude::*;
use osb_core::AppError;
use oss::endpoint::{build_url, host, EndpointConfig};
use oss::http::{
    error_meta, status_error, ErrorMeta, HttpClient, HttpConfig, OssRequest, OssResponse,
};

fn response(status: u16, headers: &[(&str, &str)]) -> OssResponse {
    OssResponse {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        body: Vec::new(),
    }
}

#[test]
fn endpoint_join_covers_path_virtual_custom_internal_and_accelerate() {
    let query = BTreeMap::new();

    let path_style = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com")
        .with_bucket("demo-bucket")
        .with_path_style(true);
    assert_eq!(
        build_url(&path_style, Some("dir/a.txt"), &query),
        "https://oss-cn-hangzhou.aliyuncs.com/demo-bucket/dir/a.txt"
    );

    let virtual_host =
        EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com").with_bucket("demo-bucket");
    assert_eq!(
        build_url(&virtual_host, Some("dir/a.txt"), &query),
        "https://demo-bucket.oss-cn-hangzhou.aliyuncs.com/dir/a.txt"
    );
    assert_eq!(
        host(&virtual_host),
        "demo-bucket.oss-cn-hangzhou.aliyuncs.com"
    );

    let custom = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com")
        .with_bucket("demo-bucket")
        .with_custom_domain("cdn.example.com");
    assert_eq!(
        build_url(&custom, Some("dir/a.txt"), &query),
        "https://cdn.example.com/demo-bucket/dir/a.txt"
    );

    let internal = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com")
        .with_bucket("demo-bucket")
        .with_internal(true);
    assert_eq!(
        host(&internal),
        "demo-bucket.oss-cn-hangzhou-internal.aliyuncs.com"
    );

    let accelerate = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com")
        .with_bucket("demo-bucket")
        .with_accelerate(true);
    assert_eq!(host(&accelerate), "demo-bucket.oss-accelerate.aliyuncs.com");
}

#[test]
fn endpoint_query_is_sorted_and_encoded() {
    let mut query = BTreeMap::new();
    query.insert("uploads".to_string(), String::new());
    query.insert("prefix".to_string(), "中文 目录/".to_string());
    let config = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com").with_bucket("demo-bucket");
    assert_eq!(
        build_url(&config, None, &query),
        "https://demo-bucket.oss-cn-hangzhou.aliyuncs.com/?prefix=%E4%B8%AD%E6%96%87%20%E7%9B%AE%E5%BD%95%2F&uploads"
    );
}

#[test]
fn error_meta_extracts_request_id_ec_code_host_id_and_status() {
    let resp = response(
        403,
        &[
            ("x-oss-request-id", "rid-1"),
            ("x-oss-ec", "0003-00000001"),
            ("x-oss-host-id", "host-1"),
        ],
    );
    assert_eq!(
        error_meta(&resp),
        ErrorMeta {
            request_id: Some("rid-1".to_string()),
            ec_code: Some("0003-00000001".to_string()),
            host_id: Some("host-1".to_string()),
            status_code: Some(403),
        }
    );
}

#[test]
fn status_mapping_covers_forbidden_not_found_timeout_and_network() {
    assert!(status_error(&response(200, &[])).is_none());
    assert_eq!(
        status_error(&response(403, &[])).unwrap().code(),
        "NO_PERMISSION"
    );
    assert_eq!(
        status_error(&response(404, &[])).unwrap().code(),
        "NOT_FOUND"
    );
    assert_eq!(status_error(&response(408, &[])).unwrap().code(), "TIMEOUT");
    assert_eq!(status_error(&response(504, &[])).unwrap().code(), "TIMEOUT");
    assert_eq!(status_error(&response(500, &[])).unwrap().code(), "NETWORK");
}

#[tokio::test]
async fn client_sends_request_payer_header_and_normalizes_error_headers() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .header("x-oss-request-payer", "requester");
        then.status(403)
            .header("x-oss-request-id", "rid-http")
            .header("x-oss-ec", "0003-00000001")
            .header("x-oss-host-id", "host-http");
    });

    let client = HttpClient::new(HttpConfig {
        request_payer: true,
        ..HttpConfig::default()
    })
    .unwrap();
    let response = client
        .send(OssRequest::new("GET", server.url("/demo-bucket")))
        .await
        .unwrap();

    assert_eq!(response.status, 403);
    let meta = error_meta(&response);
    assert_eq!(meta.request_id.as_deref(), Some("rid-http"));
    assert_eq!(meta.ec_code.as_deref(), Some("0003-00000001"));
    assert_eq!(meta.host_id.as_deref(), Some("host-http"));
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn client_retries_idempotent_requests_up_to_retry_times() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET).path("/retry");
        then.status(500);
    });
    let client = HttpClient::new(HttpConfig {
        retry_times: 2,
        request_timeout: Duration::from_secs(2),
        ..HttpConfig::default()
    })
    .unwrap();

    let response = client
        .send(OssRequest::new("GET", server.url("/retry")))
        .await
        .unwrap();
    assert_eq!(response.status, 500);
    assert_eq!(mock.hits(), 3, "1 次原始 + 2 次重试");
}

#[tokio::test]
async fn client_maps_request_timeout_to_timeout_code() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/slow");
        then.status(200).delay(Duration::from_millis(500));
    });
    let client = HttpClient::new(HttpConfig {
        request_timeout: Duration::from_millis(100),
        retry_times: 0,
        ..HttpConfig::default()
    })
    .unwrap();

    let error = client
        .send(OssRequest::new("GET", server.url("/slow")))
        .await
        .unwrap_err();
    assert!(
        matches!(error, AppError::Timeout(_)),
        "期望 TIMEOUT，实际 {error:?}"
    );
}
