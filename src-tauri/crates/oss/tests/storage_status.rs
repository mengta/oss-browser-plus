use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use oss::storage_status::parse_restore_info;
use serde_json::json;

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

#[test]
fn parse_restore_info_extracts_pairs() {
    let info = parse_restore_info(
        r#"ongoing-request="false", expiry-date="Wed, 12 Jan 2022 00:00:00 GMT""#,
    );
    assert_eq!(
        info.get("ongoing-request").map(String::as_str),
        Some("false")
    );
    assert_eq!(
        info.get("expiry-date").map(String::as_str),
        Some("Wed, 12 Jan 2022 00:00:00 GMT")
    );
}

#[tokio::test]
async fn load_storage_status_marks_restored_archive() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/a.zip");
        then.status(200).header(
            "x-oss-restore",
            r#"ongoing-request="false", expiry-date="2026-12-31""#,
        );
    });

    let mut items = vec![json!({"isFile": true, "storageClass": "Archive", "path": "a.zip"})];
    client_for(&server)
        .load_storage_status("demo-bucket", &mut items)
        .await
        .unwrap();

    assert_eq!(mock.hits(), 1);
    assert_eq!(items[0]["storageStatus"], json!(3));
    assert_eq!(items[0]["expired_time"], json!("2026-12-31"));
}

#[tokio::test]
async fn load_storage_status_marks_ongoing() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/b.zip");
        then.status(200)
            .header("x-oss-restore", r#"ongoing-request="true""#);
    });

    let mut items = vec![json!({"isFile": true, "storageClass": "Archive", "path": "b.zip"})];
    client_for(&server)
        .load_storage_status("demo-bucket", &mut items)
        .await
        .unwrap();
    assert_eq!(items[0]["storageStatus"], json!(2));
}

#[tokio::test]
async fn load_storage_status_skips_non_archive() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/c.txt");
        then.status(200);
    });

    let mut items = vec![json!({"isFile": true, "storageClass": "Standard", "path": "c.txt"})];
    client_for(&server)
        .load_storage_status("demo-bucket", &mut items)
        .await
        .unwrap();
    assert_eq!(mock.hits(), 0, "非 Archive 不发起 HEAD");
}
