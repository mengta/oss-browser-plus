use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

fn client_for(server: &MockServer) -> OssClient {
    let endpoint = EndpointConfig::new(server.address().to_string())
        .with_path_style(true)
        .with_secure(false)
        .with_bucket("demo-bucket");
    OssClient::new(
        HttpClient::new(HttpConfig::default()).unwrap(),
        OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
        endpoint,
    )
}

#[tokio::test]
async fn get_object_range_sends_range_header() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/a.bin")
            .header("range", "bytes=0-9");
        then.status(206).body(vec![7u8; 10]);
    });

    let body = client_for(&server)
        .get_object_range("demo-bucket", "a.bin", 0, 9)
        .await
        .unwrap();
    assert_eq!(body.len(), 10);
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn get_object_range_rejects_inverted_range() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/a.bin");
        then.status(206);
    });
    let error = client_for(&server)
        .get_object_range("demo-bucket", "a.bin", 10, 5)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(mock.hits(), 0);
}

#[tokio::test]
async fn get_object_bytes_reads_full_object() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/a.bin");
        then.status(200).body("hello-world");
    });
    let body = client_for(&server)
        .get_object_bytes("demo-bucket", "a.bin")
        .await
        .unwrap();
    assert_eq!(body, b"hello-world");
}

#[tokio::test]
async fn object_length_reads_content_length() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/a.bin");
        then.status(200).header("Content-Length", "100");
    });
    let length = client_for(&server)
        .object_length("demo-bucket", "a.bin")
        .await
        .unwrap();
    assert_eq!(length, 100);
}

#[tokio::test]
async fn download_forbidden_maps_to_no_permission() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/a.bin");
        then.status(403);
    });
    let error = client_for(&server)
        .get_object_bytes("demo-bucket", "a.bin")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}
#[tokio::test]
async fn object_length_falls_back_to_range_get_when_head_is_forbidden() {
    let server = MockServer::start();
    let head = server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/a.bin");
        then.status(403);
    });
    let get = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/a.bin")
            .header("range", "bytes=0-0");
        then.status(206).header("Content-Range", "bytes 0-0/12345");
    });

    let length = client_for(&server)
        .object_length("demo-bucket", "a.bin")
        .await
        .unwrap();
    assert_eq!(length, 12345);
    assert_eq!(head.hits(), 1);
    assert_eq!(get.hits(), 1);
}

#[tokio::test]
async fn head_forbidden_reports_request_id_from_fallback_get() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/a.bin");
        then.status(403).header("x-oss-request-id", "rid-head");
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/a.bin")
            .header("range", "bytes=0-0");
        then.status(403).header("x-oss-request-id", "rid-get");
    });

    let error = client_for(&server)
        .object_length("demo-bucket", "a.bin")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
    assert!(error.to_string().contains("rid-get"));
}
