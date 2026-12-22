use std::collections::BTreeMap;

use httpmock::prelude::*;
use oss::bucket::{merge_bucket_pages, parse_list_buckets};
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

const PAGE_1: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListAllMyBucketsResult>
  <Owner><ID>owner</ID></Owner>
  <Buckets>
    <Bucket><Name>b1</Name><CreationDate>2026-01-01T00:00:00.000Z</CreationDate><Location>oss-cn-hangzhou</Location></Bucket>
    <Bucket><Name>b2</Name><CreationDate>2026-01-02T00:00:00.000Z</CreationDate><Location>oss-cn-hangzhou</Location></Bucket>
  </Buckets>
  <IsTruncated>true</IsTruncated>
  <NextMarker>m2</NextMarker>
</ListAllMyBucketsResult>"#;

const PAGE_2: &str = r#"<ListAllMyBucketsResult><Buckets>
  <Bucket><Name>b3</Name></Bucket>
  <Bucket><Name>b4</Name></Bucket>
</Buckets><IsTruncated>true</IsTruncated><NextMarker>m3</NextMarker></ListAllMyBucketsResult>"#;

const PAGE_3: &str = r#"<ListAllMyBucketsResult><Buckets>
  <Bucket><Name>b5</Name></Bucket>
</Buckets><IsTruncated>false</IsTruncated></ListAllMyBucketsResult>"#;

fn client_for(server: &MockServer) -> OssClient {
    let endpoint = EndpointConfig::new(server.address().to_string())
        .with_path_style(true)
        .with_secure(false);
    OssClient::new(
        HttpClient::new(HttpConfig {
            request_timeout: std::time::Duration::from_secs(2),
            retry_times: 0,
            ..HttpConfig::default()
        })
        .unwrap(),
        OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
        endpoint,
    )
}

#[test]
fn parse_merges_three_pages_without_duplicates() {
    let page_1 = parse_list_buckets(PAGE_1);
    assert_eq!(page_1.buckets.len(), 2);
    assert!(page_1.truncated);
    assert_eq!(page_1.next_marker.as_deref(), Some("m2"));
    assert_eq!(page_1.buckets[0].name, "b1");
    assert_eq!(
        page_1.buckets[0].creation_date.as_deref(),
        Some("2026-01-01T00:00:00.000Z")
    );
    assert_eq!(
        page_1.buckets[0].location.as_deref(),
        Some("oss-cn-hangzhou")
    );

    let merged = merge_bucket_pages(&[PAGE_1, PAGE_2, PAGE_3, PAGE_1]);
    let names: Vec<&str> = merged.iter().map(|bucket| bucket.name.as_str()).collect();
    assert_eq!(names, vec!["b1", "b2", "b3", "b4", "b5"]);
}

#[tokio::test]
async fn list_all_buckets_reads_single_page_from_http() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET).path("/");
        then.status(200).body(PAGE_3);
    });

    let result = client_for(&server).list_all_buckets().await.unwrap();
    assert!(!result.restricted);
    assert_eq!(result.buckets.len(), 1);
    assert_eq!(result.buckets[0].name, "b5");
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn list_all_buckets_marks_restricted_on_forbidden() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/");
        then.status(403)
            .body("<Error><Code>AccessDenied</Code><Message>denied list buckets</Message></Error>");
    });

    let result = client_for(&server).list_all_buckets().await.unwrap();
    assert!(result.restricted, "403 应标记为列举被拒");
    assert!(result.buckets.is_empty());
    assert!(result
        .restricted_message
        .as_deref()
        .unwrap_or_default()
        .contains("AccessDenied"));
}

#[tokio::test]
async fn list_all_buckets_rejects_invalid_access_key_id_403() {
    // 鉴权失败（AK 无效）同为 HTTP 403：不得误判 restricted（否则探测误报绿点、
    // 登录放行后列表页请求全部失败），必须按真实错误码返回。
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/");
        then.status(403)
            .body("<Error><Code>InvalidAccessKeyId</Code><Message>bad key</Message></Error>");
    });

    let error = client_for(&server).list_all_buckets().await.unwrap_err();
    assert_eq!(error.code(), "InvalidAccessKeyId");
}

#[tokio::test]
async fn list_all_buckets_rejects_signature_mismatch_403() {
    // 签名错误同为 403：按 NO_PERMISSION 返回（不匹配 AccessDenied 放行模式）。
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/");
        then.status(403).body(
            "<Error><Code>SignatureDoesNotMatch</Code><Message>bad signature</Message></Error>",
        );
    });

    let error = client_for(&server).list_all_buckets().await.unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}

#[tokio::test]
async fn delete_bucket_reports_bucket_not_empty_conflict() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(DELETE).path("/demo-bucket");
        then.status(409)
            .body("<Error><Code>BucketNotEmpty</Code><Message>not empty</Message></Error>");
    });

    let error = client_for(&server)
        .delete_bucket("demo-bucket")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CONFLICT");
    assert!(error.message().contains("BucketNotEmpty"));
}

#[tokio::test]
async fn delete_empty_bucket_succeeds() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(DELETE).path("/empty-bucket");
        then.status(204);
    });

    client_for(&server)
        .delete_bucket("empty-bucket")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn create_bucket_sends_acl_header() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT)
            .path("/new-bucket")
            .header("x-oss-acl", "private");
        then.status(200);
    });

    client_for(&server)
        .create_bucket("new-bucket", Some("private"))
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[test]
fn endpoint_getter_returns_host() {
    let endpoint = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com").with_bucket("demo");
    let client = OssClient::new(
        HttpClient::new(HttpConfig::default()).unwrap(),
        OssCredentials::new("ak", "sk"),
        endpoint,
    );
    assert_eq!(
        client.get_oss_endpoint(),
        "demo.oss-cn-hangzhou.aliyuncs.com"
    );
    let _ = BTreeMap::<String, String>::new();
}
