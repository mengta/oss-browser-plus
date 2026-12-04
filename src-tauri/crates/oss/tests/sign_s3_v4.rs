use std::collections::BTreeMap;

use oss::client::OssCredentials;
use oss::provider::ProviderKind;
use oss::signer::{signer_for, SignContext};

const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[test]
fn s3_sigv4_signs_content_hash_and_signed_headers() {
    let query = BTreeMap::new();
    let headers = BTreeMap::new();
    let output = signer_for(ProviderKind::AwsS3)
        .sign(
            &OssCredentials::new("AKIDEXAMPLE", "SECRET"),
            &SignContext {
                method: "GET",
                scheme: "https",
                host: "demo.s3.us-east-1.amazonaws.com",
                path: "/a.txt",
                query: &query,
                headers: &headers,
                body: None,
                region: "us-east-1",
                bucket: Some("demo"),
                key: Some("a.txt"),
            },
        )
        .unwrap();
    assert_eq!(
        output.headers.get("x-amz-content-sha256").unwrap(),
        EMPTY_SHA256
    );
    let date = output.headers.get("x-amz-date").unwrap();
    assert_eq!(date.len(), 16);
    assert!(date.ends_with('Z'));
    let auth = output.headers.get("Authorization").unwrap();
    assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/"));
    assert!(auth.contains("/us-east-1/s3/aws4_request"));
    assert!(auth.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date"));
    assert!(auth.contains("Signature="));
}

#[test]
fn s3_sigv4_includes_security_token_for_sts() {
    let query = BTreeMap::new();
    let headers = BTreeMap::new();
    let output = signer_for(ProviderKind::AwsS3)
        .sign(
            &OssCredentials::new("AKID", "SECRET").with_security_token("session-token"),
            &SignContext {
                method: "PUT",
                scheme: "https",
                host: "demo.s3.us-east-1.amazonaws.com",
                path: "/a.txt",
                query: &query,
                headers: &headers,
                body: Some(b"hello"),
                region: "us-east-1",
                bucket: Some("demo"),
                key: Some("a.txt"),
            },
        )
        .unwrap();
    assert_eq!(
        output.headers.get("x-amz-security-token").unwrap(),
        "session-token"
    );
    let auth = output.headers.get("Authorization").unwrap();
    assert!(auth.contains("x-amz-security-token"));
    assert_ne!(
        output.headers.get("x-amz-content-sha256").unwrap(),
        EMPTY_SHA256
    );
}

#[test]
fn s3_presign_contains_expected_query_parameters() {
    let query = BTreeMap::new();
    let headers = BTreeMap::new();
    let url = signer_for(ProviderKind::AwsS3)
        .presign(
            &OssCredentials::new("AKID", "SECRET").with_security_token("session-token"),
            &SignContext {
                method: "GET",
                scheme: "https",
                host: "demo.s3.eu-west-1.amazonaws.com",
                path: "/a.txt",
                query: &query,
                headers: &headers,
                body: None,
                region: "eu-west-1",
                bucket: Some("demo"),
                key: Some("a.txt"),
            },
            900,
        )
        .unwrap();
    assert!(url.starts_with("https://demo.s3.eu-west-1.amazonaws.com/a.txt?"));
    assert!(url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
    assert!(url.contains("X-Amz-Credential=AKID"));
    assert!(url.contains("X-Amz-Expires=900"));
    assert!(url.contains("X-Amz-SignedHeaders=host"));
    assert!(url.contains("X-Amz-Security-Token=session-token"));
    assert!(url.contains("X-Amz-Signature="));
}
