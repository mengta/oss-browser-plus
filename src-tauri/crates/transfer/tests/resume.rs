#![allow(clippy::field_reassign_with_default)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use transfer::checkpoint::{DownloadCheckpoint, UploadCheckpoint};
use transfer::control::{is_canceled, CancelToken};
use transfer::download::{download_file_resume, DownloadOptions};
use transfer::upload::{upload_file_resume, UploadOptions};

static SEQ: AtomicU64 = AtomicU64::new(0);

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

fn temp_file(bytes: &[u8]) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-resume-{}-{seq}.bin", std::process::id()));
    fs::write(&path, bytes).unwrap();
    path
}

fn temp_target() -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-resume-out-{}-{seq}.bin", std::process::id()));
    let _ = fs::remove_file(&path);
    path
}

#[tokio::test]
async fn upload_resume_reuses_upload_id_and_skips_done_part() {
    let server = MockServer::start();
    let data: Vec<u8> = (0..250u32).map(|value| value as u8).collect();
    let path = temp_file(&data);

    // 若复用 uploadId 生效，initiate 不应被调用
    let initiate = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/r.bin")
            .query_param_exists("uploads");
        then.status(200).body("<InitiateMultipartUploadResult><UploadId>NEW</UploadId></InitiateMultipartUploadResult>");
    });
    // 仅 part2/part3 应被上传（part1 已完成）
    let part1 = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/r.bin")
            .query_param("partNumber", "1");
        then.status(200).header("ETag", "\"NEW1\"");
    });
    let part2 = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/r.bin")
            .query_param("partNumber", "2")
            .query_param("uploadId", "UP-R");
        then.status(200).header("ETag", "\"E2\"");
    });
    let part3 = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/r.bin")
            .query_param("partNumber", "3")
            .query_param("uploadId", "UP-R");
        then.status(200).header("ETag", "\"E3\"");
    });
    let complete = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/r.bin")
            .query_param("uploadId", "UP-R")
            .body_contains("<ETag>\"E1\"</ETag>")
            .body_contains("<ETag>\"E2\"</ETag>");
        then.status(200);
    });

    let mut opts = UploadOptions::new("demo-bucket", "r.bin", path.to_str().unwrap());
    opts.part_size = 100;
    let mut checkpoint = UploadCheckpoint::default();
    checkpoint.set_upload_id("UP-R");
    checkpoint.chunk_size = 100;
    checkpoint.mark_part(1, "\"E1\"".to_string(), 100);

    let outcome = upload_file_resume(
        &client_for(&server),
        &opts,
        &mut checkpoint,
        &CancelToken::new(),
        |_, _| {},
    )
    .await
    .unwrap();

    assert!(outcome.multipart);
    assert_eq!(outcome.parts, 3);
    assert_eq!(initiate.hits(), 0, "应复用 uploadId，不再 initiate");
    assert_eq!(part1.hits(), 0, "part1 已完成应跳过");
    assert_eq!(part2.hits(), 1);
    assert_eq!(part3.hits(), 1);
    assert_eq!(complete.hits(), 1);
    assert_eq!(checkpoint.done_part_numbers().len(), 3);
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn upload_resume_aborts_when_cancelled() {
    let server = MockServer::start();
    let path = temp_file(&[0u8; 250]);
    let any = server.mock(|when, then| {
        when.method(POST).path("/demo-bucket/c.bin");
        then.status(200);
    });

    let mut opts = UploadOptions::new("demo-bucket", "c.bin", path.to_str().unwrap());
    opts.part_size = 100;
    let cancel = CancelToken::new();
    cancel.cancel();
    let mut checkpoint = UploadCheckpoint::default();
    let error = upload_file_resume(
        &client_for(&server),
        &opts,
        &mut checkpoint,
        &cancel,
        |_, _| {},
    )
    .await
    .unwrap_err();
    assert!(is_canceled(&error));
    assert_eq!(any.hits(), 0, "取消后不应发起任何请求");
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn download_resume_skips_done_chunks() {
    let server = MockServer::start();
    let save = temp_target();
    // 预写已完成的首片内容
    let mut initial = vec![1u8; 100];
    initial.resize(250, 0);
    fs::write(&save, &initial).unwrap();

    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/d.bin");
        then.status(200).header("Content-Length", "250");
    });
    // 不 mock bytes=0-99（应跳过）
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/d.bin")
            .header("range", "bytes=100-199");
        then.status(206).body(vec![2u8; 100]);
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/d.bin")
            .header("range", "bytes=200-249");
        then.status(206).body(vec![3u8; 50]);
    });

    let mut opts = DownloadOptions::new("demo-bucket", "d.bin", save.to_str().unwrap());
    opts.part_size = 100;
    let mut checkpoint = DownloadCheckpoint::default();
    checkpoint.chunk_size = 100;
    checkpoint.mark_done(0);

    let outcome = download_file_resume(
        &client_for(&server),
        &opts,
        &mut checkpoint,
        &CancelToken::new(),
        |_, _| {},
    )
    .await
    .unwrap();

    assert_eq!(outcome.total, 250);
    let written = fs::read(&save).unwrap();
    assert_eq!(&written[0..100], &vec![1u8; 100][..], "首片保留原内容");
    assert_eq!(&written[100..200], &vec![2u8; 100][..]);
    assert_eq!(&written[200..250], &vec![3u8; 50][..]);
    assert!(checkpoint.is_done(0) && checkpoint.is_done(100) && checkpoint.is_done(200));
    fs::remove_file(&save).ok();
}

#[tokio::test]
async fn download_resume_aborts_when_cancelled_before_head() {
    let server = MockServer::start();
    let save = temp_target();
    let head = server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/x.bin");
        then.status(200).header("Content-Length", "10");
    });

    let opts = DownloadOptions::new("demo-bucket", "x.bin", save.to_str().unwrap());
    let cancel = CancelToken::new();
    cancel.cancel();
    let mut checkpoint = DownloadCheckpoint::default();
    let error = download_file_resume(
        &client_for(&server),
        &opts,
        &mut checkpoint,
        &cancel,
        |_, _| {},
    )
    .await
    .unwrap_err();
    assert!(is_canceled(&error));
    assert_eq!(head.hits(), 0, "取消后不应发起 HEAD");
    let _ = fs::remove_file(&save);
}
