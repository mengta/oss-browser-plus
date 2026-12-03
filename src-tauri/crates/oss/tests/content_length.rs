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
        OssCredentials::new("AK", "SK"),
        endpoint,
    )
}

#[tokio::test]
async fn put_object_sends_content_length() {
    let server = MockServer::start();
    let m = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/k.bin")
            .header_exists("content-length");
        then.status(200);
    });
    client_for(&server)
        .put_object_bytes("demo-bucket", "k.bin", vec![1, 2, 3], None)
        .await
        .unwrap();
    assert_eq!(m.hits(), 1, "no content-length header seen");
}

#[tokio::test]
async fn upload_part_sends_content_length() {
    let server = MockServer::start();
    let m = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.bin")
            .query_param("partNumber", "1")
            .query_param("uploadId", "U")
            .header_exists("content-length");
        then.status(200).header("ETag", "\"e\"");
    });
    client_for(&server)
        .upload_part("demo-bucket", "a.bin", "U", 1, vec![9, 9])
        .await
        .unwrap();
    assert_eq!(m.hits(), 1, "no content-length header seen (part)");
}

#[tokio::test]
async fn put_empty_object_sends_content_length() {
    let server = MockServer::start();
    let m = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/empty.bin")
            .header_exists("content-length");
        then.status(200);
    });
    client_for(&server)
        .put_object_bytes("demo-bucket", "empty.bin", Vec::new(), None)
        .await
        .unwrap();
    assert_eq!(m.hits(), 1, "empty put missing content-length");
}

#[tokio::test]
async fn initiate_multipart_sends_content_length() {
    let server = MockServer::start();
    let m = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/big.bin")
            .query_param_exists("uploads")
            .header_exists("content-length");
        then.status(200).body(
            "<InitiateMultipartUploadResult><UploadId>UP</UploadId></InitiateMultipartUploadResult>",
        );
    });
    client_for(&server)
        .initiate_multipart_upload("demo-bucket", "big.bin", None)
        .await
        .unwrap();
    assert_eq!(m.hits(), 1, "initiate missing content-length");
}

#[tokio::test]
async fn create_folder_sends_content_length() {
    let server = MockServer::start();
    let m = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/dir/")
            .header_exists("content-length");
        then.status(200);
    });
    client_for(&server)
        .create_folder("demo-bucket", "dir/")
        .await
        .unwrap();
    assert_eq!(m.hits(), 1, "create_folder missing content-length");
}
