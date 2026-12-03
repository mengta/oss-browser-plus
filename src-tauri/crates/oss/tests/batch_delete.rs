use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use httpmock::prelude::*;
use oss::batch::{BatchItem, BatchProgress};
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

fn recorder() -> (
    Arc<Mutex<Vec<BatchProgress>>>,
    impl FnMut(&BatchProgress) + Send,
) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let notify = move |progress: &BatchProgress| {
        sink.lock().unwrap().push(*progress);
    };
    (seen, notify)
}

fn delete_result(keys: &[&str], errors: &[(&str, &str)]) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DeleteResult>");
    for key in keys {
        xml.push_str(&format!("<Deleted><Key>{key}</Key></Deleted>"));
    }
    for (key, message) in errors {
        xml.push_str(&format!(
            "<Error><Key>{key}</Key><Code>AccessDenied</Code><Message>{message}</Message></Error>"
        ));
    }
    xml.push_str("</DeleteResult>");
    xml
}

#[tokio::test]
async fn delete_object_sends_delete_request() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(DELETE).path("/demo-bucket/a.txt");
        then.status(204);
    });

    client_for(&server)
        .delete_object("demo-bucket", "a.txt")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn delete_multi_files_posts_signed_delete_body() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket")
            .query_param_exists("delete")
            .header_exists("content-md5")
            .body_contains("<Object><Key>a.txt</Key></Object>")
            .body_contains("<Object><Key>b.txt</Key></Object>");
        then.status(200)
            .body(delete_result(&["a.txt", "b.txt"], &[]));
    });

    let keys = vec!["a.txt".to_string(), "b.txt".to_string()];
    let failures = client_for(&server)
        .delete_multi_files("demo-bucket", &keys)
        .await
        .unwrap();
    assert!(failures.is_empty());
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn delete_multi_files_reports_per_item_errors() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(POST).path("/demo-bucket");
        then.status(200)
            .body(delete_result(&["ok.txt"], &[("bad.txt", "AccessDenied")]));
    });

    let keys = vec!["ok.txt".to_string(), "bad.txt".to_string()];
    let failures = client_for(&server)
        .delete_multi_files("demo-bucket", &keys)
        .await
        .unwrap();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].item.path, "bad.txt");
    assert_eq!(failures[0].message, "AccessDenied");
}

const FOLDER_PAGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <Prefix>dir/</Prefix>
  <MaxKeys>1000</MaxKeys>
  <IsTruncated>false</IsTruncated>
  <Contents><Key>dir/</Key><Size>0</Size></Contents>
  <Contents><Key>dir/a.txt</Key><Size>10</Size></Contents>
</ListBucketResult>"#;

#[tokio::test]
async fn delete_folder_lists_prefix_then_batches_delete() {
    let server = MockServer::start();
    let list = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/")
            .query_param("max-keys", "1000");
        then.status(200).body(FOLDER_PAGE);
    });
    let delete = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket")
            .query_param_exists("delete")
            .body_contains("<Key>dir/</Key>")
            .body_contains("<Key>dir/a.txt</Key>");
        then.status(200)
            .body(delete_result(&["dir/", "dir/a.txt"], &[]));
    });

    let (seen, mut notify) = recorder();
    let failures = client_for(&server)
        .delete_folder(
            "demo-bucket",
            "dir/",
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await
        .unwrap();

    assert!(failures.is_empty());
    assert_eq!(list.hits(), 1);
    assert_eq!(delete.hits(), 1);
    let last = *seen.lock().unwrap().last().unwrap();
    assert_eq!(last.total, 2);
    assert_eq!(last.current, 2);
}

#[tokio::test]
async fn delete_files_mixes_folders_and_files_with_partial_failures() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param("prefix", "dir/");
        then.status(200).body(FOLDER_PAGE);
    });
    server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket")
            .body_contains("<Key>dir/a.txt</Key>")
            .body_contains("<Key>dir/</Key>");
        then.status(200)
            .body(delete_result(&["dir/", "dir/a.txt"], &[]));
    });
    server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket")
            .body_contains("<Key>bad.txt</Key>")
            .body_contains("<Key>ok.txt</Key>");
        then.status(200)
            .body(delete_result(&["ok.txt"], &[("bad.txt", "AccessDenied")]));
    });

    let items = vec![
        BatchItem::new("dir/", "dir", true),
        BatchItem::new("ok.txt", "ok.txt", false),
        BatchItem::new("bad.txt", "bad.txt", false),
    ];
    let (seen, mut notify) = recorder();
    let failures = client_for(&server)
        .delete_files(
            "demo-bucket",
            &items,
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await;

    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].item.path, "bad.txt");
    let last = *seen.lock().unwrap().last().unwrap();
    assert_eq!(last.total, 4, "2 个目录对象 + 2 个文件");
    assert_eq!(last.current, 3);
    assert_eq!(last.error_count, 1);
}

#[tokio::test]
async fn delete_files_stops_without_requests_when_cancelled() {
    let server = MockServer::start();
    let delete = server.mock(|when, then| {
        when.method(POST).path("/demo-bucket");
        then.status(200).body(delete_result(&[], &[]));
    });

    let items = vec![BatchItem::new("a.txt", "a.txt", false)];
    let (_, mut notify) = recorder();
    let failures = client_for(&server)
        .delete_files(
            "demo-bucket",
            &items,
            &AtomicBool::new(true),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await;

    assert_eq!(delete.hits(), 0);
    assert_eq!(failures.len(), 1);
    assert!(failures[0].message.contains("cancel"));
}

#[tokio::test]
async fn delete_files_with_99_success_and_one_failure() {
    let server = MockServer::start();
    let keys: Vec<String> = (0..100).map(|index| format!("file-{index}.txt")).collect();
    let mut deleted: Vec<&str> = Vec::new();
    for key in keys.iter().take(99) {
        deleted.push(key.as_str());
    }
    server.mock(|when, then| {
        when.method(POST).path("/demo-bucket");
        then.status(200)
            .body(delete_result(&deleted, &[("file-99.txt", "AccessDenied")]));
    });

    let items: Vec<BatchItem> = keys
        .iter()
        .map(|key| BatchItem::new(key.clone(), key.clone(), false))
        .collect();
    let (seen, mut notify) = recorder();
    let failures = client_for(&server)
        .delete_files(
            "demo-bucket",
            &items,
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await;

    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].item.path, "file-99.txt");
    let last = *seen.lock().unwrap().last().unwrap();
    assert_eq!(last.total, 100);
    assert_eq!(last.current, 99);
    assert_eq!(last.error_count, 1);
}
