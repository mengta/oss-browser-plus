use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use serde_json::json;
use transfer::download::DownloadOptions;
use transfer::manager::{ClientFactory, ManagerConfig, ProgressSink, TransferManager};
use transfer::task::TaskSnapshot;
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

fn manager() -> (Arc<TransferManager>, Arc<Mutex<Vec<TaskSnapshot>>>) {
    let events: Arc<Mutex<Vec<TaskSnapshot>>> = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    let sink: ProgressSink = Arc::new(move |snapshot: &TaskSnapshot| {
        sink_events.lock().unwrap().push(snapshot.clone());
    });
    let config = ManagerConfig {
        max_upload: 3,
        max_download: 1,
        checkpoint_dir: std::env::temp_dir().join("osb-tm-cp"),
    };
    (TransferManager::new(config, sink), events)
}

fn temp_file(bytes: &[u8]) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-tm-{}-{seq}.bin", std::process::id()));
    fs::write(&path, bytes).unwrap();
    path
}

async fn wait_terminal(manager: &Arc<TransferManager>, task_id: &str) -> String {
    for _ in 0..400 {
        if let Some(task) = manager
            .get_tasks()
            .into_iter()
            .find(|task| task.task_id == task_id)
        {
            if ["finished", "failed", "canceled", "paused"].contains(&task.status.as_str()) {
                return task.status;
            }
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("task {task_id} did not reach terminal state");
}

async fn wait_status(manager: &Arc<TransferManager>, task_id: &str, wanted: &str) {
    let got = wait_terminal(manager, task_id).await;
    assert_eq!(got, wanted);
}

#[tokio::test]
async fn upload_task_runs_to_finished_with_progress_events() {
    let server = MockServer::start();
    let put = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/up.txt");
        then.status(200);
    });
    let path = temp_file(b"hello");
    let (manager, events) = manager();
    let opts = UploadOptions::new("demo-bucket", "up.txt", path.to_str().unwrap());
    let id = manager.create_upload(
        client_factory(&server),
        opts,
        json!({"name":"up.txt","path":path.to_str().unwrap()}),
        json!({"bucket":"demo-bucket","key":"up.txt"}),
    );

    manager.resume(&id).unwrap();
    wait_status(&manager, &id, "finished").await;
    assert_eq!(put.hits(), 1);
    let task = manager
        .get_tasks()
        .into_iter()
        .find(|t| t.task_id == id)
        .unwrap();
    assert_eq!(task.percent, 100);
    assert_eq!(task.prog.loaded, 5);
    // 至少有一条 finished 事件被推送
    let saw_finished = events
        .lock()
        .unwrap()
        .iter()
        .any(|s| s.status == "finished");
    assert!(saw_finished, "进度 sink 未收到 finished 事件");
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn download_task_runs_to_finished_writing_file() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/d.txt");
        then.status(200).header("Content-Length", "5");
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/d.txt")
            .header("range", "bytes=0-4");
        then.status(206).body("hello");
    });

    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut save = std::env::temp_dir();
    save.push(format!("osb-tm-down-{}-{seq}.txt", std::process::id()));
    let _ = fs::remove_file(&save);

    let (manager, _events) = manager();
    let opts = DownloadOptions::new("demo-bucket", "d.txt", save.to_str().unwrap());
    let id = manager.create_download(
        client_factory(&server),
        opts,
        json!({"bucket":"demo-bucket","key":"d.txt"}),
        json!({"name":"d.txt","path":save.to_str().unwrap()}),
    );

    manager.resume(&id).unwrap();
    wait_status(&manager, &id, "finished").await;
    assert_eq!(fs::read(&save).unwrap(), b"hello");
    let _ = fs::remove_file(&save);
}

#[tokio::test]
async fn failed_task_exposes_error_detail_and_clear_failed() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/bad.txt");
        then.status(403);
    });
    let path = temp_file(b"hello");
    let (manager, _events) = manager();
    let opts = UploadOptions::new("demo-bucket", "bad.txt", path.to_str().unwrap());
    let id = manager.create_upload(
        client_factory(&server),
        opts,
        json!({"name":"bad.txt"}),
        json!({"bucket":"demo-bucket","key":"bad.txt"}),
    );

    manager.resume(&id).unwrap();
    wait_status(&manager, &id, "failed").await;
    let detail = manager.error_detail(&id).unwrap();
    assert_eq!(detail["ecCode"], "NO_PERMISSION");
    assert_eq!(manager.clear_failed(), 1);
    assert!(manager.get_tasks().iter().all(|t| t.task_id != id));
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn clear_removes_task_record() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/c.txt");
        then.status(200);
    });
    let path = temp_file(b"x");
    let (manager, _events) = manager();
    let opts = UploadOptions::new("demo-bucket", "c.txt", path.to_str().unwrap());
    let id = manager.create_upload(
        client_factory(&server),
        opts,
        json!({}),
        json!({"bucket":"demo-bucket","key":"c.txt"}),
    );
    manager.resume(&id).unwrap();
    wait_status(&manager, &id, "finished").await;
    manager.clear(&id).unwrap();
    assert!(manager.get_tasks().iter().all(|t| t.task_id != id));
    fs::remove_file(&path).ok();
}

#[test]
fn error_detail_unknown_task_is_not_found() {
    let (manager, _events) = manager();
    let error = manager.error_detail("nope").unwrap_err();
    assert_eq!(error.code(), "NOT_FOUND");
}

#[tokio::test]
async fn upload_autostarts_without_resume() {
    let server = MockServer::start();
    let put = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/auto.txt");
        then.status(200);
    });
    let path = temp_file(b"auto");
    let (manager, _events) = manager();
    let opts = UploadOptions::new("demo-bucket", "auto.txt", path.to_str().unwrap());
    let id = manager.create_upload(
        client_factory(&server),
        opts,
        json!({"name":"auto.txt"}),
        json!({"bucket":"demo-bucket","key":"auto.txt"}),
    );
    // 前端未 resume 时，后端 150ms 兜底自动启动
    wait_status(&manager, &id, "finished").await;
    assert_eq!(put.hits(), 1);
    fs::remove_file(&path).ok();
}
