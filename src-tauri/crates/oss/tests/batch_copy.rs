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

const FOLDER_PAGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <Prefix>dir/</Prefix>
  <MaxKeys>1000</MaxKeys>
  <IsTruncated>false</IsTruncated>
  <Contents><Key>dir/</Key><Size>0</Size></Contents>
  <Contents><Key>dir/a.txt</Key><Size>10</Size></Contents>
</ListBucketResult>"#;

#[tokio::test]
async fn create_folder_puts_zero_length_object_with_trailing_slash() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/new-dir/");
        then.status(200);
    });

    client_for(&server)
        .create_folder("demo-bucket", "new-dir/")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn create_folder_rejects_key_without_trailing_slash() {
    let server = MockServer::start();
    let error = client_for(&server)
        .create_folder("demo-bucket", "new-dir")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
}

#[tokio::test]
async fn create_folder_maps_forbidden_to_no_permission() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/denied/");
        then.status(403);
    });

    let error = client_for(&server)
        .create_folder("demo-bucket", "denied/")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}

#[tokio::test]
async fn copy_object_sends_encoded_copy_source_header() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(PUT)
            .path("/target-bucket/dst/a.txt")
            .header("x-oss-copy-source", "/source-bucket/src%2Fa.txt");
        then.status(200);
    });

    client_for(&server)
        .copy_object("source-bucket", "src/a.txt", "target-bucket", "dst/a.txt")
        .await
        .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn move_file_deletes_source_only_when_not_copy() {
    let server = MockServer::start();
    let copy = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/new.txt");
        then.status(200);
    });
    let delete = server.mock(|when, then| {
        when.method(DELETE).path("/demo-bucket/old.txt");
        then.status(204);
    });

    client_for(&server)
        .move_file("demo-bucket", "old.txt", "new.txt", true)
        .await
        .unwrap();
    assert_eq!(copy.hits(), 1);
    assert_eq!(delete.hits(), 0, "复制模式不得删除源对象");

    client_for(&server)
        .move_file("demo-bucket", "old.txt", "new.txt", false)
        .await
        .unwrap();
    assert_eq!(copy.hits(), 2);
    assert_eq!(delete.hits(), 1, "移动模式复制成功后删除源对象");
}

#[tokio::test]
async fn move_file_keeps_source_when_copy_fails() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/new.txt");
        then.status(403);
    });
    let delete = server.mock(|when, then| {
        when.method(DELETE).path("/demo-bucket/old.txt");
        then.status(204);
    });

    let error = client_for(&server)
        .move_file("demo-bucket", "old.txt", "new.txt", false)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
    assert_eq!(delete.hits(), 0, "复制失败时不得删除源对象");
}

#[tokio::test]
async fn copy_files_copies_each_file_and_reports_progress() {
    let server = MockServer::start();
    let copy = server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/a.txt");
        then.status(200);
    });
    let copy_b = server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/b.txt");
        then.status(200);
    });

    let items = vec![
        BatchItem::new("a.txt", "a.txt", false).with_bucket("source-bucket"),
        BatchItem::new("b.txt", "b.txt", false).with_bucket("source-bucket"),
    ];
    let (seen, mut notify) = recorder();
    let failures = client_for(&server)
        .copy_files(
            &items,
            "target-bucket",
            "dst",
            false,
            "",
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await
        .unwrap();

    assert!(failures.is_empty());
    assert_eq!(copy.hits(), 1);
    assert_eq!(copy_b.hits(), 1);
    let last = *seen.lock().unwrap().last().unwrap();
    assert_eq!(last.current, 2);
    assert_eq!(last.total, 2);
    assert_eq!(last.error_count, 0);
}

#[tokio::test]
async fn copy_files_recurses_folder_and_moves_placeholder_on_success() {
    let server = MockServer::start();
    let list = server.mock(|when, then| {
        when.method(GET)
            .path("/source-bucket")
            .query_param("prefix", "dir/")
            .query_param("max-keys", "1000");
        then.status(200).body(FOLDER_PAGE);
    });
    let placeholder = server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/dir/");
        then.status(200);
    });
    let child = server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/dir/a.txt");
        then.status(200);
    });
    let delete_child = server.mock(|when, then| {
        when.method(DELETE).path("/source-bucket/dir/a.txt");
        then.status(204);
    });
    let delete_placeholder = server.mock(|when, then| {
        when.method(DELETE).path("/source-bucket/dir/");
        then.status(204);
    });

    let items = vec![BatchItem::new("dir/", "dir", true).with_bucket("source-bucket")];
    let (seen, mut notify) = recorder();
    let failures = client_for(&server)
        .copy_files(
            &items,
            "target-bucket",
            "dst",
            true,
            "",
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await
        .unwrap();

    assert!(failures.is_empty());
    assert_eq!(list.hits(), 1);
    assert_eq!(placeholder.hits(), 0, "非空目录不复制占位对象");
    assert_eq!(child.hits(), 1);
    assert_eq!(delete_child.hits(), 1);
    assert_eq!(delete_placeholder.hits(), 1, "移动成功后删除源目录占位对象");
    assert!(seen.lock().unwrap().iter().any(|p| p.total == 1));
}

#[tokio::test]
async fn copy_files_copies_placeholder_for_empty_folder() {
    let server = MockServer::start();
    let empty_page = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <Prefix>empty/</Prefix>
  <MaxKeys>1000</MaxKeys>
  <IsTruncated>false</IsTruncated>
  <Contents><Key>empty/</Key><Size>0</Size></Contents>
</ListBucketResult>"#;
    server.mock(|when, then| {
        when.method(GET)
            .path("/source-bucket")
            .query_param("prefix", "empty/");
        then.status(200).body(empty_page);
    });
    let placeholder = server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/empty/");
        then.status(200);
    });
    let delete_placeholder = server.mock(|when, then| {
        when.method(DELETE).path("/source-bucket/empty/");
        then.status(204);
    });

    let items = vec![BatchItem::new("empty/", "empty", true).with_bucket("source-bucket")];
    let (_, mut notify) = recorder();
    let failures = client_for(&server)
        .copy_files(
            &items,
            "target-bucket",
            "dst",
            true,
            "",
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await
        .unwrap();

    assert!(failures.is_empty());
    assert_eq!(placeholder.hits(), 1, "空目录占位对象需一并复制");
    assert_eq!(delete_placeholder.hits(), 1);
}

#[tokio::test]
async fn copy_files_records_failure_and_keeps_source() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/denied.txt");
        then.status(403);
    });
    let delete = server.mock(|when, then| {
        when.method(DELETE).path("/source-bucket/denied.txt");
        then.status(204);
    });

    let items =
        vec![BatchItem::new("denied.txt", "denied.txt", false).with_bucket("source-bucket")];
    let (seen, mut notify) = recorder();
    let failures = client_for(&server)
        .copy_files(
            &items,
            "target-bucket",
            "dst",
            true,
            "",
            &AtomicBool::new(false),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await
        .unwrap();

    assert_eq!(delete.hits(), 0);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].item.path, "denied.txt");
    assert!(failures[0].message.contains("permission") || failures[0].message.contains("denied"));
    let last = *seen.lock().unwrap().last().unwrap();
    assert_eq!(last.error_count, 1);
}

#[tokio::test]
async fn copy_files_stops_after_cancel() {
    let server = MockServer::start();
    let copy = server.mock(|when, then| {
        when.method(PUT).path("/target-bucket/dst/a.txt");
        then.status(200);
    });
    let items = vec![BatchItem::new("a.txt", "a.txt", false).with_bucket("source-bucket")];
    let (_, mut notify) = recorder();
    let failures = client_for(&server)
        .copy_files(
            &items,
            "target-bucket",
            "dst",
            false,
            "",
            &AtomicBool::new(true),
            &mut BatchProgress::new(),
            &mut notify,
        )
        .await
        .unwrap();

    assert_eq!(copy.hits(), 0);
    assert_eq!(failures.len(), 1);
    assert!(failures[0].message.contains("cancel"));
}
