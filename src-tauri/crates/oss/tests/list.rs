use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use oss::list::{basename, parse_list_objects, DEFAULT_MAX_KEYS};

const PAGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <Prefix>dir/</Prefix>
  <Marker></Marker>
  <MaxKeys>500</MaxKeys>
  <Delimiter>/</Delimiter>
  <IsTruncated>true</IsTruncated>
  <NextMarker>dir/sub/doc.txt</NextMarker>
  <Contents>
    <Key>dir/</Key><Size>0</Size><LastModified>2026-01-01T00:00:00.000Z</LastModified>
  </Contents>
  <Contents>
    <Key>dir/a.txt</Key><Size>1024</Size><LastModified>2026-01-02T00:00:00.000Z</LastModified>
    <ETag>"etag-a"</ETag><StorageClass>Standard</StorageClass>
  </Contents>
  <CommonPrefixes><Prefix>dir/</Prefix></CommonPrefixes>
  <CommonPrefixes><Prefix>dir/sub/</Prefix></CommonPrefixes>
</ListBucketResult>"#;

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
fn parse_list_objects_normalizes_folders_files_and_marker() {
    let result = parse_list_objects(PAGE, "dir/");
    assert_eq!(result.items.len(), 2, "prefix 自身条目与目录自身应被过滤");
    assert!(result.truncated);
    assert_eq!(result.marker.as_deref(), Some("dir/sub/doc.txt"));

    let folder = &result.items[0];
    assert!(folder.is_folder);
    assert_eq!(folder.item_type, "folder");
    assert_eq!(folder.name, "sub");
    assert_eq!(folder.path, "dir/sub/");

    let file = &result.items[1];
    assert!(!file.is_folder);
    assert_eq!(file.is_file, Some(true));
    assert_eq!(file.name, "a.txt");
    assert_eq!(file.path, "dir/a.txt");
    assert_eq!(file.size, Some(1024));
    assert_eq!(file.etag.as_deref(), Some("etag-a"));
    assert_eq!(file.storage_class.as_deref(), Some("Standard"));
    assert_eq!(basename("dir/sub/"), "sub");
}

#[tokio::test]
async fn list_files_sends_prefix_delimiter_and_marker() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .query_param("delimiter", "/")
            .query_param("max-keys", "500")
            .query_param("marker", "m2");
        then.status(200).body(PAGE);
    });

    let result = client_for(&server)
        .list_files("demo-bucket", "dir/", "m2", DEFAULT_MAX_KEYS)
        .await
        .unwrap();
    assert_eq!(result.items.len(), 2);
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn list_files_omits_marker_for_first_page() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .query_param("delimiter", "/");
        then.status(200).body(
            "<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>dir/b.txt</Key><Size>5</Size></Contents></ListBucketResult>",
        );
    });

    let result = client_for(&server)
        .list_files("demo-bucket", "dir/", "", DEFAULT_MAX_KEYS)
        .await
        .unwrap();
    assert_eq!(result.items.len(), 1);
    assert!(!result.truncated);
    assert_eq!(result.marker, None);
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn list_files_omits_empty_prefix_parameter() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .matches(|req: &HttpMockRequest| {
                req.query_params
                    .as_ref()
                    .is_none_or(|params| params.iter().all(|(name, _)| name != "prefix"))
            });
        then.status(200)
            .body("<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>");
    });

    let result = client_for(&server)
        .list_files("demo-bucket", "", "", DEFAULT_MAX_KEYS)
        .await
        .unwrap();
    assert!(!result.truncated);
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn list_files_maps_forbidden_to_no_permission() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket");
        then.status(403)
            .body("<Error><Code>AccessDenied</Code></Error>");
    });

    let error = client_for(&server)
        .list_files("demo-bucket", "dir/", "", DEFAULT_MAX_KEYS)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}
