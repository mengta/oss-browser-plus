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
async fn restore_file_posts_days_payload() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/arch.zip")
            .query_param_exists("restore")
            .body_contains("<Days>7</Days>");
        then.status(202);
    });

    client_for(&server)
        .restore_file("demo-bucket", "arch.zip", 7)
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn restore_file_rejects_zero_days_without_request() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(POST).path("/demo-bucket/arch.zip");
        then.status(202);
    });

    let error = client_for(&server)
        .restore_file("demo-bucket", "arch.zip", 0)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(mock.hits(), 0);
}

#[tokio::test]
async fn restore_file_maps_403_to_no_permission() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(POST).path("/demo-bucket/arch.zip");
        then.status(403);
    });

    let error = client_for(&server)
        .restore_file("demo-bucket", "arch.zip", 3)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}
