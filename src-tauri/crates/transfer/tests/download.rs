use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use transfer::download::{download_file, DownloadOptions};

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

fn temp_dir() -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!("osb-down-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[tokio::test]
async fn download_writes_ranged_chunks_into_nested_dirs() {
    let server = MockServer::start();
    let root = temp_dir();
    let save = root.join("a").join("b").join("c").join("out.bin");

    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/big.bin");
        then.status(200).header("Content-Length", "250");
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/big.bin")
            .header("range", "bytes=0-99");
        then.status(206).body(vec![1u8; 100]);
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/big.bin")
            .header("range", "bytes=100-199");
        then.status(206).body(vec![2u8; 100]);
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/big.bin")
            .header("range", "bytes=200-249");
        then.status(206).body(vec![3u8; 50]);
    });

    let mut opts = DownloadOptions::new("demo-bucket", "big.bin", save.to_str().unwrap());
    opts.part_size = 100;
    let outcome = download_file(&client_for(&server), &opts, |_, _| {})
        .await
        .unwrap();

    assert_eq!(outcome.total, 250);
    assert_eq!(outcome.parts, 3);
    let written = fs::read(&save).unwrap();
    assert_eq!(written.len(), 250);
    assert_eq!(&written[0..100], &vec![1u8; 100][..]);
    assert_eq!(&written[100..200], &vec![2u8; 100][..]);
    assert_eq!(&written[200..250], &vec![3u8; 50][..]);
    fs::remove_dir_all(&root).ok();
}

#[tokio::test]
async fn download_small_file_single_range() {
    let server = MockServer::start();
    let root = temp_dir();
    let save = root.join("small.txt");

    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/s.txt");
        then.status(200).header("Content-Length", "5");
    });
    let get = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/s.txt")
            .header("range", "bytes=0-4");
        then.status(206).body("hello");
    });

    let opts = DownloadOptions::new("demo-bucket", "s.txt", save.to_str().unwrap());
    let outcome = download_file(&client_for(&server), &opts, |_, _| {})
        .await
        .unwrap();
    assert_eq!(outcome.parts, 1);
    assert_eq!(fs::read(&save).unwrap(), b"hello");
    assert_eq!(get.hits(), 1);
    fs::remove_dir_all(&root).ok();
}

#[tokio::test]
async fn download_crc_mismatch_reports_io() {
    let server = MockServer::start();
    let root = temp_dir();
    let save = root.join("s.txt");

    server.mock(|when, then| {
        when.method(httpmock::Method::HEAD)
            .path("/demo-bucket/s.txt");
        then.status(200).header("Content-Length", "5");
    });
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket/s.txt")
            .header("range", "bytes=0-4");
        then.status(206).body("hello");
    });

    let mut opts = DownloadOptions::new("demo-bucket", "s.txt", save.to_str().unwrap());
    opts.expected_crc64 = Some("999".to_string());
    let error = download_file(&client_for(&server), &opts, |_, _| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "IO");
    fs::remove_dir_all(&root).ok();
}
