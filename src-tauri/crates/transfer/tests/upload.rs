use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::crc64::crc64_str;
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};
use transfer::upload::{upload_file, UploadOptions};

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
    path.push(format!("osb-up-{}-{seq}.bin", std::process::id()));
    fs::write(&path, bytes).unwrap();
    path
}

#[tokio::test]
async fn small_file_uses_simple_put() {
    let server = MockServer::start();
    let data = b"hello".to_vec();
    let path = temp_file(&data);
    let put = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/small.txt");
        then.status(200);
    });

    let mut opts = UploadOptions::new("demo-bucket", "small.txt", path.to_str().unwrap());
    opts.part_size = 1024;
    let outcome = upload_file(&client_for(&server), &opts, |_, _| {})
        .await
        .unwrap();

    assert!(!outcome.multipart);
    assert_eq!(outcome.total, 5);
    assert_eq!(outcome.crc64, crc64_str(&data));
    assert_eq!(put.hits(), 1);
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn large_file_uses_multipart_parts() {
    let server = MockServer::start();
    let data: Vec<u8> = (0..250u32).map(|value| value as u8).collect();
    let path = temp_file(&data);

    let initiate = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/big.bin")
            .query_param_exists("uploads");
        then.status(200).body(
            r#"<?xml version="1.0"?><InitiateMultipartUploadResult><UploadId>UP-BIG</UploadId></InitiateMultipartUploadResult>"#,
        );
    });
    let part1 = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/big.bin")
            .query_param("partNumber", "1")
            .query_param("uploadId", "UP-BIG");
        then.status(200).header("ETag", "\"P1\"");
    });
    let part2 = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/big.bin")
            .query_param("partNumber", "2")
            .query_param("uploadId", "UP-BIG");
        then.status(200).header("ETag", "\"P2\"");
    });
    let part3 = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/big.bin")
            .query_param("partNumber", "3")
            .query_param("uploadId", "UP-BIG");
        then.status(200).header("ETag", "\"P3\"");
    });
    let complete = server.mock(|when, then| {
        when.method(POST)
            .path("/demo-bucket/big.bin")
            .query_param("uploadId", "UP-BIG");
        then.status(200);
    });

    let mut opts = UploadOptions::new("demo-bucket", "big.bin", path.to_str().unwrap());
    opts.part_size = 100;
    let mut last = (0u64, 0u64);
    let outcome = upload_file(&client_for(&server), &opts, |loaded, total| {
        last = (loaded, total);
    })
    .await
    .unwrap();

    assert!(outcome.multipart);
    assert_eq!(outcome.parts, 3);
    assert_eq!(outcome.total, 250);
    assert_eq!(last, (250, 250), "末次进度应为满值");
    assert_eq!(initiate.hits(), 1);
    assert_eq!(part1.hits(), 1);
    assert_eq!(part2.hits(), 1);
    assert_eq!(part3.hits(), 1);
    assert_eq!(complete.hits(), 1);
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn crc64_mismatch_aborts_before_any_request() {
    let server = MockServer::start();
    let path = temp_file(b"hello");
    let put = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/x.txt");
        then.status(200);
    });

    let mut opts = UploadOptions::new("demo-bucket", "x.txt", path.to_str().unwrap());
    opts.expected_crc64 = Some("123".to_string());
    let error = upload_file(&client_for(&server), &opts, |_, _| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "IO");
    assert_eq!(put.hits(), 0, "CRC 不符不得发起上传");
    fs::remove_file(&path).ok();
}

#[tokio::test]
async fn missing_local_file_reports_io() {
    let server = MockServer::start();
    let opts = UploadOptions::new("demo-bucket", "gone.bin", "Z:/not/here-osb.bin");
    let error = upload_file(&client_for(&server), &opts, |_, _| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "IO");
}
