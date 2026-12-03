use httpmock::prelude::*;
use oss::acl::{parse_acl, DEFAULT_ACL};
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

const POLICY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<AccessControlPolicy>
  <Owner><ID>owner</ID></Owner>
  <AccessControlList><Grant>public-read</Grant></AccessControlList>
</AccessControlPolicy>"#;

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

#[test]
fn parse_acl_reads_grant_and_falls_back_to_default() {
    assert_eq!(parse_acl(POLICY), "public-read");
    assert_eq!(
        parse_acl("<AccessControlPolicy></AccessControlPolicy>"),
        DEFAULT_ACL
    );
    assert_eq!(parse_acl(""), DEFAULT_ACL);
}

#[tokio::test]
async fn get_bucket_acl_requests_acl_subresource() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("acl");
        then.status(200).body(POLICY);
    });

    let acl = client_for(&server)
        .get_bucket_acl("demo-bucket")
        .await
        .unwrap();
    assert_eq!(acl, "public-read");
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn update_bucket_acl_sends_acl_header() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket")
            .query_param_exists("acl")
            .header("x-oss-acl", "private");
        then.status(200);
    });

    client_for(&server)
        .update_bucket_acl("demo-bucket", "private")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn get_and_update_object_acl_use_object_key() {
    let server = MockServer::start();
    let get_mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/a.txt")
            .query_param_exists("acl");
        then.status(200).body(POLICY);
    });
    let put_mock = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.txt")
            .query_param_exists("acl")
            .header("x-oss-acl", "public-read-write");
        then.status(200);
    });

    let client = client_for(&server);
    assert_eq!(
        client.get_object_acl("demo-bucket", "a.txt").await.unwrap(),
        "public-read"
    );
    client
        .update_object_acl("demo-bucket", "a.txt", "public-read-write")
        .await
        .unwrap();
    assert_eq!(get_mock.hits(), 1);
    assert_eq!(put_mock.hits(), 1);
}

#[tokio::test]
async fn acl_forbidden_maps_to_no_permission() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket");
        then.status(403);
    });

    let error = client_for(&server)
        .get_bucket_acl("demo-bucket")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}
#[tokio::test]
async fn update_acl_rejects_unknown_value_without_request() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket");
        then.status(200);
    });

    let error = client_for(&server)
        .update_bucket_acl("demo-bucket", "public-whatever")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(mock.hits(), 0, "非法 ACL 不得发起请求");

    let error = client_for(&server)
        .update_object_acl("demo-bucket", "a.txt", "default")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(mock.hits(), 0);
}
