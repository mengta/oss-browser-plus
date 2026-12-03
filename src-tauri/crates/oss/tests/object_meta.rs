use httpmock::prelude::*;
use httpmock::Method;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

fn client_for(server: &MockServer) -> OssClient {
    let endpoint = EndpointConfig::new(server.address().to_string())
        .with_path_style(true)
        .with_secure(false);
    OssClient::new(
        HttpClient::new(HttpConfig::default()).unwrap(),
        OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
        endpoint,
    )
}

#[tokio::test]
async fn check_file_exists_returns_status_headers_and_metadata() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/notes/a.txt");
        then.status(200)
            .header("content-type", "text/plain")
            .header("content-length", "5")
            .header("etag", "\"etag-a\"")
            .header("x-oss-meta-owner", "alice");
    });

    let data = client_for(&server)
        .check_file_exists("demo-bucket", "notes/a.txt")
        .await
        .unwrap();

    assert_eq!(mock.hits(), 1);
    assert_eq!(data["status"], 200);
    assert_eq!(data["headers"]["content-type"], "text/plain");
    assert_eq!(data["headers"]["content-length"], "5");
    assert_eq!(data["headers"]["etag"], "\"etag-a\"");
    assert_eq!(data["meta"]["owner"], "alice");
    assert_eq!(data["res"]["headers"]["content-length"], "5");
}

#[tokio::test]
async fn check_file_exists_maps_missing_object_to_not_found() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/missing.txt");
        then.status(404);
    });

    let error = client_for(&server)
        .check_file_exists("demo-bucket", "missing.txt")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NOT_FOUND");
}

const FOLDER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <Prefix>dir/</Prefix>
  <MaxKeys>1</MaxKeys>
  <KeyCount>1</KeyCount>
  <IsTruncated>false</IsTruncated>
  <Contents><Key>dir/a.txt</Key><Size>10</Size></Contents>
</ListBucketResult>"#;

#[tokio::test]
async fn check_folder_exists_uses_single_key_page() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .query_param("max-keys", "1");
        then.status(200).body(FOLDER_XML);
    });

    assert!(client_for(&server)
        .check_folder_exists("demo-bucket", "dir/")
        .await
        .unwrap());
    assert_eq!(mock.hits(), 1);

    let empty = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult><Prefix>dir/</Prefix><KeyCount>0</KeyCount></ListBucketResult>"#;
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "empty/");
        then.status(200).body(empty);
    });
    assert!(!client_for(&server)
        .check_folder_exists("demo-bucket", "empty/")
        .await
        .unwrap());
}

#[tokio::test]
async fn check_folder_exists_maps_forbidden_to_no_permission() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "denied/");
        then.status(403);
    });

    let error = client_for(&server)
        .check_folder_exists("demo-bucket", "denied/")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}
