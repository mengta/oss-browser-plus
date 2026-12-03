use std::time::Duration;

use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use oss::probe::{probe_url, probe_url_with_timeout, PROBE_TIMEOUT};

fn http() -> HttpClient {
    HttpClient::new(HttpConfig {
        request_timeout: Duration::from_secs(2),
        retry_times: 0,
        ..HttpConfig::default()
    })
    .unwrap()
}

fn client_for(server: &MockServer) -> OssClient {
    let endpoint = EndpointConfig::new(server.address().to_string())
        .with_path_style(true)
        .with_secure(false);
    OssClient::new(
        http(),
        OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
        endpoint,
    )
}

#[tokio::test]
async fn probe_reports_missing_object_as_reachable_with_status() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD).path("/missing.txt");
        then.status(404);
    });

    let result = probe_url(&http(), &server.url("/missing.txt")).await;
    assert!(result.reachable, "404 是可达状态，不应视为探测失败");
    assert_eq!(result.status_code, Some(404));
}

#[tokio::test]
async fn probe_times_out_without_caching() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD).path("/slow");
        then.status(200).delay(Duration::from_millis(500));
    });

    let result =
        probe_url_with_timeout(&http(), &server.url("/slow"), Duration::from_millis(100)).await;
    assert!(!result.reachable);
    assert_eq!(result.status_code, None);
    assert_eq!(PROBE_TIMEOUT.as_secs(), 3);
}

#[tokio::test]
async fn head_object_works_without_list_permission() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/dir/a.txt");
        then.status(200)
            .header("content-length", "1024")
            .header("etag", "\"etag-fixture\"")
            .header("last-modified", "Sat, 29 Nov 2026 00:00:00 GMT")
            .header("x-oss-storage-class", "Standard");
    });

    let meta = client_for(&server)
        .head_object("demo-bucket", "dir/a.txt")
        .await
        .unwrap();
    assert_eq!(meta.bucket, "demo-bucket");
    assert_eq!(meta.key, "dir/a.txt");
    assert_eq!(meta.content_length, Some(1024));
    assert_eq!(meta.etag.as_deref(), Some("etag-fixture"));
    assert_eq!(meta.storage_class.as_deref(), Some("Standard"));
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn head_object_maps_missing_to_not_found() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/none.txt");
        then.status(404);
    });

    let error = client_for(&server)
        .head_object("demo-bucket", "none.txt")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NOT_FOUND");
}
