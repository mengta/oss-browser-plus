use std::collections::BTreeMap;

use oss::client::OssCredentials;
use oss::provider::ProviderKind;
use oss::signer::{signer_for, SignContext};

fn ctx<'a>(
    query: &'a BTreeMap<String, String>,
    headers: &'a BTreeMap<String, String>,
) -> SignContext<'a> {
    SignContext {
        method: "GET",
        scheme: "https",
        host: "demo.cos.ap-guangzhou.myqcloud.com",
        path: "/a.txt",
        query,
        headers,
        body: None,
        region: "ap-guangzhou",
        bucket: Some("demo"),
        key: Some("a.txt"),
    }
}

#[test]
fn cos_signature_contains_required_parameters() {
    let query = BTreeMap::new();
    let headers = BTreeMap::new();
    let output = signer_for(ProviderKind::TencentCos)
        .sign(
            &OssCredentials::new("SecretIdTest", "SecretKeyTest"),
            &ctx(&query, &headers),
        )
        .unwrap();
    let auth = output.headers.get("Authorization").unwrap();
    assert!(auth.starts_with("q-sign-algorithm=sha1&q-ak=SecretIdTest"));
    assert!(auth.contains("q-header-list=host"));
    assert!(auth.contains("q-url-param-list="));
    assert!(auth.contains("q-signature="));
}

#[test]
fn cos_signature_includes_query_and_security_token_header() {
    let mut query = BTreeMap::new();
    query.insert("uploads".to_string(), String::new());
    let mut headers = BTreeMap::new();
    headers.insert(
        "x-cos-security-token".to_string(),
        "sts-token".to_string(),
    );
    let output = signer_for(ProviderKind::TencentCos)
        .sign(
            &OssCredentials::new("AK", "SK").with_security_token("sts-token"),
            &ctx(&query, &headers),
        )
        .unwrap();
    let auth = output.headers.get("Authorization").unwrap();
    assert!(auth.contains("q-url-param-list=uploads"));
    assert!(auth.contains("q-header-list=host;x-cos-security-token"));
}

#[test]
fn cos_presign_contains_authorization_query() {
    let query = BTreeMap::new();
    let headers = BTreeMap::new();
    let url = signer_for(ProviderKind::TencentCos)
        .presign(
            &OssCredentials::new("AK", "SK"),
            &ctx(&query, &headers),
            600,
        )
        .unwrap();
    assert!(url.starts_with("https://demo.cos.ap-guangzhou.myqcloud.com/a.txt?"));
    assert!(url.contains("q-sign-algorithm=sha1"));
    assert!(url.contains("q-signature="));
}