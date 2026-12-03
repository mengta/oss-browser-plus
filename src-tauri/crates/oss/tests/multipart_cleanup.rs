use httpmock::prelude::*;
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

const PAGE_ONE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListMultipartUploadsResult>
  <IsTruncated>false</IsTruncated>
  <Upload><Key>a.txt</Key><UploadId>up-1</UploadId><Initiated>2026-12-01T00:00:00Z</Initiated><StorageClass>Standard</StorageClass></Upload>
  <Upload><Key>dir/b.txt</Key><UploadId>up-2</UploadId><Initiated>2026-12-01T01:00:00Z</Initiated><StorageClass>IA</StorageClass></Upload>
</ListMultipartUploadsResult>"#;

#[tokio::test]
async fn list_all_uploads_maps_fields() {
    let server = MockServer::start();
    let list = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("uploads")
            .query_param("max-uploads", "100");
        then.status(200).body(PAGE_ONE);
    });

    let uploads = client_for(&server)
        .list_all_uploads("demo-bucket")
        .await
        .unwrap();

    assert_eq!(list.hits(), 1);
    assert_eq!(uploads.len(), 2);
    assert_eq!(uploads[0]["name"], "a.txt");
    assert_eq!(uploads[0]["uploadId"], "up-1");
    assert_eq!(uploads[0]["storageClass"], "Standard");
    assert_eq!(uploads[1]["name"], "dir/b.txt");
}

#[tokio::test]
async fn list_all_uploads_follows_markers() {
    let server = MockServer::start();
    // 带 marker 的响应先注册，避免通配 mock 抢占后续分页请求
    let second = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("key-marker", "a.txt")
            .query_param("upload-id-marker", "up-1");
        then.status(200).body(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ListMultipartUploadsResult>
  <IsTruncated>false</IsTruncated>
  <Upload><Key>b.txt</Key><UploadId>up-2</UploadId></Upload>
</ListMultipartUploadsResult>"#,
        );
    });
    let first = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("uploads")
            .query_param_exists("max-uploads");
        then.status(200).body(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ListMultipartUploadsResult>
  <IsTruncated>true</IsTruncated>
  <NextKeyMarker>a.txt</NextKeyMarker>
  <NextUploadIdMarker>up-1</NextUploadIdMarker>
  <Upload><Key>a.txt</Key><UploadId>up-1</UploadId></Upload>
</ListMultipartUploadsResult>"#,
        );
    });

    let uploads = client_for(&server)
        .list_all_uploads("demo-bucket")
        .await
        .unwrap();

    assert_eq!(uploads.len(), 2, "分页应合并两页");
    assert_eq!(first.hits(), 1);
    assert_eq!(second.hits(), 1);
    assert_eq!(uploads[1]["name"], "b.txt");
}

#[tokio::test]
async fn abort_uploads_continues_after_one_failure() {
    let server = MockServer::start();
    let ok = server.mock(|when, then| {
        when.method(DELETE)
            .path("/demo-bucket/a.txt")
            .query_param("uploadId", "up-1");
        then.status(204);
    });
    let denied = server.mock(|when, then| {
        when.method(DELETE)
            .path("/demo-bucket/b.txt")
            .query_param("uploadId", "up-2");
        then.status(403);
    });

    let failures = client_for(&server)
        .abort_uploads(
            "demo-bucket",
            &[
                ("a.txt".to_string(), "up-1".to_string()),
                ("b.txt".to_string(), "up-2".to_string()),
            ],
        )
        .await;

    assert_eq!(ok.hits(), 1);
    assert_eq!(denied.hits(), 1);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].item.path, "b.txt");
}

#[tokio::test]
async fn abort_all_lists_then_aborts_every_upload() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("uploads");
        then.status(200).body(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ListMultipartUploadsResult>
  <IsTruncated>false</IsTruncated>
  <Upload><Key>x.txt</Key><UploadId>up-x</UploadId></Upload>
</ListMultipartUploadsResult>"#,
        );
    });
    let abort = server.mock(|when, then| {
        when.method(DELETE)
            .path("/demo-bucket/x.txt")
            .query_param("uploadId", "up-x");
        then.status(204);
    });

    let failures = client_for(&server)
        .abort_all_uploads("demo-bucket")
        .await
        .unwrap();

    assert!(failures.is_empty());
    assert_eq!(abort.hits(), 1);
}

#[tokio::test]
async fn empty_upload_list_aborts_nothing() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("uploads");
        then.status(200).body(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ListMultipartUploadsResult><IsTruncated>false</IsTruncated></ListMultipartUploadsResult>"#,
        );
    });
    let abort = server.mock(|when, then| {
        when.method(DELETE).path("/demo-bucket");
        then.status(204);
    });

    let failures = client_for(&server)
        .abort_all_uploads("demo-bucket")
        .await
        .unwrap();
    assert!(failures.is_empty());
    assert_eq!(abort.hits(), 0);
}
