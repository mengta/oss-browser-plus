use std::time::{Duration, UNIX_EPOCH};

use httpmock::prelude::*;
use oss::http::{HttpClient, HttpConfig};
use ram_sts::sts::{assume_role, endpoint_url, iso8601, AssumeRoleRequest, StsCredentials};

fn client() -> HttpClient {
    HttpClient::new(HttpConfig {
        retry_times: 0,
        ..HttpConfig::default()
    })
    .expect("http client")
}

fn credentials() -> StsCredentials {
    StsCredentials {
        access_key_id: "LTAI-FIXTURE-ACCESS".to_string(),
        access_key_secret: "LTAI-FIXTURE-SECRET".to_string(),
        security_token: None,
    }
}

fn request<'a>(credentials: &'a StsCredentials, endpoint: &'a str) -> AssumeRoleRequest<'a> {
    AssumeRoleRequest {
        credentials,
        role_arn: "acs:ram::1234567890:role/oss-reader",
        policy: None,
        duration_seconds: Some(3600),
        endpoint: Some(endpoint),
        signature_nonce: "0123456789abcdef0123456789abcdef",
        timestamp: "2026-12-01T08:00:00Z",
        session_name: "oss-browser-plus",
    }
}

#[tokio::test]
async fn success_returns_credentials_and_request_id() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "AssumeRole")
            .query_param("RoleArn", "acs:ram::1234567890:role/oss-reader")
            .query_param("RoleSessionName", "oss-browser-plus")
            .query_param("DurationSeconds", "3600")
            .query_param_exists("Signature");
        then.status(200).body(
            r#"{"Credentials":{"AccessKeyId":"STS.AK","AccessKeySecret":"sts-secret","SecurityToken":"sts-token","Expiration":"2026-12-01T09:00:00Z"},"RequestId":"rid-success"}"#,
        );
    });

    let credentials = credentials();
    let endpoint = server.base_url();
    let data = assume_role(&client(), &request(&credentials, &endpoint))
        .await
        .expect("assume role");

    assert_eq!(mock.hits(), 1);
    assert_eq!(data["Credentials"]["AccessKeyId"], "STS.AK");
    assert_eq!(data["Credentials"]["SecurityToken"], "sts-token");
    assert_eq!(data["RequestId"], "rid-success");
}

#[tokio::test]
async fn expired_token_is_recognizable() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/").query_param("Action", "AssumeRole");
        then.status(400).body(
            r#"{"Code":"InvalidSecurityToken.Expired","Message":"The security token has expired.","RequestId":"rid-expired"}"#,
        );
    });

    let credentials = credentials();
    let endpoint = server.base_url();
    let error = assume_role(&client(), &request(&credentials, &endpoint))
        .await
        .expect_err("expired");

    assert_eq!(error.code, "InvalidSecurityToken.Expired");
    assert_eq!(error.request_id.as_deref(), Some("rid-expired"));
    assert_eq!(error.status_code, 400);
}

#[tokio::test]
async fn forbidden_role_reports_code_and_request_id() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET).path("/").query_param("Action", "AssumeRole");
        then.status(403).body(
            r#"{"Code":"InvalidAccessKeyId.NotFound","Message":"Specified access key is not found.","RequestId":"rid-forbidden"}"#,
        );
    });

    let credentials = credentials();
    let endpoint = server.base_url();
    let error = assume_role(&client(), &request(&credentials, &endpoint))
        .await
        .expect_err("forbidden");

    assert_eq!(error.code, "InvalidAccessKeyId.NotFound");
    assert_eq!(error.request_id.as_deref(), Some("rid-forbidden"));
    assert_eq!(error.status_code, 403);
}

#[tokio::test]
async fn invalid_arguments_do_not_send_request() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET).path("/");
        then.status(200).body("{}");
    });

    let credentials = credentials();
    let endpoint = server.base_url();
    let mut invalid = request(&credentials, &endpoint);
    invalid.role_arn = "";
    let error = assume_role(&client(), &invalid).await.unwrap_err();
    assert_eq!(error.code, "INVALID_ARG");

    let mut invalid = request(&credentials, &endpoint);
    invalid.duration_seconds = Some(800);
    let error = assume_role(&client(), &invalid).await.unwrap_err();
    assert_eq!(error.code, "INVALID_ARG");

    assert_eq!(mock.hits(), 0, "非法参数不得发起请求");
}

#[test]
fn endpoint_url_supports_all_forms() {
    assert_eq!(endpoint_url(None), "https://sts.aliyuncs.com");
    assert_eq!(endpoint_url(Some("")), "https://sts.aliyuncs.com");
    assert_eq!(
        endpoint_url(Some("sts-vpc.cn-hangzhou.aliyuncs.com")),
        "https://sts-vpc.cn-hangzhou.aliyuncs.com"
    );
    assert_eq!(
        endpoint_url(Some("http://127.0.0.1:8080/")),
        "http://127.0.0.1:8080"
    );
}

#[test]
fn iso8601_formats_utc_timestamp() {
    assert_eq!(
        iso8601(UNIX_EPOCH + Duration::from_secs(0)),
        "1970-01-01T00:00:00Z"
    );
    assert_eq!(
        iso8601(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
        "2023-11-14T22:13:20Z"
    );
    assert_eq!(
        iso8601(UNIX_EPOCH + Duration::from_secs(951_782_400)),
        "2000-02-29T00:00:00Z"
    );
}
