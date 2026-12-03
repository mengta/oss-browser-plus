use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use serde_json::json;
use transfer::account_lifecycle::{matches_account, should_stop};
use transfer::errors::{build, redact};
use transfer::manager::{ClientFactory, ManagerConfig, ProgressSink, TransferManager};
use transfer::upload::UploadOptions;

static SEQ: AtomicU64 = AtomicU64::new(0);

fn client_factory(server: &MockServer) -> ClientFactory {
    let address = server.address().to_string();
    Arc::new(move || {
        let endpoint = EndpointConfig::new(address.clone())
            .with_path_style(true)
            .with_secure(false)
            .with_bucket("demo-bucket");
        OssClient::new(
            HttpClient::new(HttpConfig::default()).unwrap(),
            OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
            endpoint,
        )
    })
}

fn manager() -> Arc<TransferManager> {
    let sink: ProgressSink = Arc::new(|_: &transfer::task::TaskSnapshot| {});
    TransferManager::new(
        ManagerConfig {
            max_upload: 5,
            max_download: 5,
            checkpoint_dir: std::env::temp_dir().join("osb-ed-cp"),
        },
        sink,
    )
}

fn temp_file(bytes: &[u8]) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-ed-{}-{seq}.bin", std::process::id()));
    fs::write(&path, bytes).unwrap();
    path
}

async fn wait_terminal(manager: &Arc<TransferManager>, id: &str) -> String {
    for _ in 0..400 {
        if let Some(task) = manager
            .get_tasks()
            .into_iter()
            .find(|task| task.task_id == id)
        {
            if ["finished", "failed", "canceled", "paused"].contains(&task.status.as_str()) {
                return task.status;
            }
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("task {id} not terminal");
}

#[test]
fn redact_masks_secret_value() {
    let out = redact("AccessKeySecret=SECRET123 other");
    assert_eq!(out, "AccessKeySecret=*** other");
    assert!(!out.contains("SECRET123"));
    let out2 = redact("securityToken:tok-xyz");
    assert_eq!(out2, "securityToken:***");
}

#[test]
fn build_error_detail_has_three_fields_and_no_secret() {
    let detail = build("AccessDenied", "req-1", "AccessKeySecret=abcd bad request");
    assert_eq!(detail.ec_code, "AccessDenied");
    assert_eq!(detail.request_id, "req-1");
    assert_eq!(detail.message, "AccessKeySecret=*** bad request");
    assert!(!detail.message.contains("abcd"));
}

#[test]
fn account_lifecycle_pure_decisions() {
    assert!(matches_account(Some("A"), "A"));
    assert!(!matches_account(Some("B"), "A"));
    assert!(!matches_account(None, "A"));
    assert!(should_stop(Some("A"), "A"));
    assert!(!should_stop(Some("B"), "A"));
}

#[tokio::test]
async fn manager_tags_and_filters_by_account() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/a.txt");
        then.status(200);
    });
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/b.txt");
        then.status(200);
    });
    let manager = manager();
    let file_a = temp_file(b"aaa");
    let file_b = temp_file(b"bbb");

    let id_a = manager.create_upload(
        client_factory(&server),
        UploadOptions::new("demo-bucket", "a.txt", file_a.to_str().unwrap()),
        json!({"name":"a.txt"}),
        json!({"bucket":"demo-bucket","key":"a.txt"}),
    );
    manager.set_account(&id_a, "ACCT-A").unwrap();
    let id_b = manager.create_upload(
        client_factory(&server),
        UploadOptions::new("demo-bucket", "b.txt", file_b.to_str().unwrap()),
        json!({"name":"b.txt"}),
        json!({"bucket":"demo-bucket","key":"b.txt"}),
    );
    manager.set_account(&id_b, "ACCT-B").unwrap();
    manager.resume(&id_a).unwrap();
    manager.resume(&id_b).unwrap();

    wait_terminal(&manager, &id_a).await;
    wait_terminal(&manager, &id_b).await;

    let a_tasks = manager.get_tasks_for_account("ACCT-A");
    assert_eq!(a_tasks.len(), 1);
    assert_eq!(a_tasks[0].task_id, id_a);
    let b_tasks = manager.get_tasks_for_account("ACCT-B");
    assert_eq!(b_tasks.len(), 1);
    assert_eq!(b_tasks[0].task_id, id_b);

    assert_eq!(manager.stop_account("ACCT-A"), 1);
    fs::remove_file(&file_a).ok();
    fs::remove_file(&file_b).ok();
}

#[tokio::test]
async fn failed_task_error_detail_three_fields() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/bad.txt");
        then.status(403);
    });
    let manager = manager();
    let path = temp_file(b"x");
    let id = manager.create_upload(
        client_factory(&server),
        UploadOptions::new("demo-bucket", "bad.txt", path.to_str().unwrap()),
        json!({"name":"bad.txt"}),
        json!({"bucket":"demo-bucket","key":"bad.txt"}),
    );
    manager.resume(&id).unwrap();
    wait_terminal(&manager, &id).await;
    let detail = manager.error_detail(&id).unwrap();
    assert!(detail.get("ecCode").is_some());
    assert!(detail.get("requestId").is_some());
    assert!(detail.get("message").is_some());
    assert_eq!(detail["ecCode"], "NO_PERMISSION");
    fs::remove_file(&path).ok();
}
