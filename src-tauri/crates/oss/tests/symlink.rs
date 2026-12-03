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
async fn get_symlink_reads_target() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/link.txt")
            .query_param_exists("symlink");
        then.status(200)
            .body(r#"<?xml version="1.0"?><SymlinkTarget>target/real.txt</SymlinkTarget>"#);
    });

    let target = client_for(&server)
        .get_symlink("demo-bucket", "link.txt")
        .await
        .unwrap();
    assert_eq!(target, "target/real.txt");
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn put_symlink_sends_encoded_target_header() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/link.txt")
            .query_param_exists("symlink")
            .header("x-oss-symlink-target", "target%2Freal.txt");
        then.status(200);
    });

    client_for(&server)
        .put_symlink("demo-bucket", "link.txt", "target/real.txt")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn put_symlink_rejects_empty_target_without_request() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/link.txt");
        then.status(200);
    });

    let error = client_for(&server)
        .put_symlink("demo-bucket", "link.txt", "   ")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(mock.hits(), 0);
}
