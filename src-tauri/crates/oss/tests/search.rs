use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

fn no_marker(request: &HttpMockRequest) -> bool {
    request
        .query_params
        .as_ref()
        .map(|params| !params.iter().any(|(key, _)| key == "marker"))
        .unwrap_or(true)
}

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

const PAGE1: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <IsTruncated>true</IsTruncated>
  <NextMarker>dir/b.txt</NextMarker>
  <Contents><Key>dir/a.txt</Key><Size>10</Size><StorageClass>Standard</StorageClass></Contents>
  <CommonPrefixes><Prefix>dir/sub/</Prefix></CommonPrefixes>
</ListBucketResult>"#;

const PAGE2: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <IsTruncated>false</IsTruncated>
  <Contents><Key>dir/c.txt</Key><Size>20</Size><StorageClass>Standard</StorageClass></Contents>
</ListBucketResult>"#;

#[tokio::test]
async fn list_all_files_merges_pages() {
    let server = MockServer::start();
    let first = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .matches(no_marker);
        then.status(200).body(PAGE1);
    });
    let second = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .query_param("marker", "dir/b.txt");
        then.status(200).body(PAGE2);
    });

    let items = client_for(&server)
        .list_all_files("demo-bucket", "dir/", false)
        .await
        .unwrap();

    let paths: Vec<&str> = items.iter().map(|item| item.path.as_str()).collect();
    assert!(paths.contains(&"dir/sub/"), "dirs={paths:?}");
    assert!(paths.contains(&"dir/a.txt"), "dirs={paths:?}");
    assert!(paths.contains(&"dir/c.txt"), "dirs={paths:?}");
    assert_eq!(items.len(), 3);
    assert_eq!(first.hits(), 1);
    assert_eq!(second.hits(), 1);

    let file = items.iter().find(|item| item.path == "dir/a.txt").unwrap();
    assert!(!file.is_folder);
    assert_eq!(file.name, "a.txt", "对象名去掉前缀");
    let folder = items.iter().find(|item| item.path == "dir/sub/").unwrap();
    assert!(folder.is_folder);
}

#[tokio::test]
async fn list_all_files_folder_only_uses_delimiter_and_skips_objects() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .query_param_exists("delimiter");
        then.status(200).body(PAGE2);
    });

    let items = client_for(&server)
        .list_all_files("demo-bucket", "dir/", true)
        .await
        .unwrap();

    assert_eq!(mock.hits(), 1);
    assert!(items.is_empty(), "folderOnly 应忽略 Contents: {items:?}");
}

#[tokio::test]
async fn list_all_files_empty_result() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket");
        then.status(200).body(
            r#"<?xml version="1.0"?><ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>"#,
        );
    });

    let items = client_for(&server)
        .list_all_files("demo-bucket", "empty/", false)
        .await
        .unwrap();
    assert!(items.is_empty());
}
