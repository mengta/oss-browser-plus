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
async fn initiate_returns_upload_id() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/a.bin")
            .query_param_exists("uploads");
        then.status(200).body(
            r#"<?xml version="1.0"?><InitiateMultipartUploadResult><UploadId>UP-1</UploadId></InitiateMultipartUploadResult>"#,
        );
    });

    let upload_id = client_for(&server)
        .initiate_multipart_upload("demo-bucket", "a.bin", Some("application/octet-stream"))
        .await
        .unwrap();
    assert_eq!(upload_id, "UP-1");
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn upload_part_returns_etag() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.bin")
            .query_param("partNumber", "1")
            .query_param("uploadId", "UP-1");
        then.status(200).header("ETag", "\"E1\"");
    });

    let etag = client_for(&server)
        .upload_part("demo-bucket", "a.bin", "UP-1", 1, vec![1, 2, 3])
        .await
        .unwrap();
    assert_eq!(etag, "\"E1\"");
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn upload_part_rejects_part_number_zero() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/a.bin");
        then.status(200);
    });
    let error = client_for(&server)
        .upload_part("demo-bucket", "a.bin", "UP-1", 0, vec![])
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(mock.hits(), 0);
}

#[tokio::test]
async fn complete_sends_part_list() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/a.bin")
            .query_param("uploadId", "UP-1")
            .body_contains("<PartNumber>1</PartNumber>")
            .body_contains("<ETag>\"E1\"</ETag>");
        then.status(200);
    });

    client_for(&server)
        .complete_multipart_upload("demo-bucket", "a.bin", "UP-1", &[(1, "\"E1\"".to_string())])
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn abort_sends_delete() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(DELETE)
            .path("/demo-bucket/a.bin")
            .query_param("uploadId", "UP-1");
        then.status(204);
    });

    client_for(&server)
        .abort_multipart_upload("demo-bucket", "a.bin", "UP-1")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}
