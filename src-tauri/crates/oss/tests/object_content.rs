use httpmock::prelude::*;
use httpmock::Method;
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

const TEXT: &str = "hello 世界";
const LIMIT_PLUS_ONE: &str = "5242881";

#[tokio::test]
async fn get_content_returns_utf8_text() {
    let server = MockServer::start();
    let head = server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200).header("content-length", "11");
    });
    let get = server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/a.txt");
        then.status(200).body(TEXT);
    });

    let data = client_for(&server)
        .get_content("demo-bucket", "a.txt")
        .await
        .unwrap();

    assert_eq!(data["content"], TEXT);
    assert_eq!(head.hits(), 1);
    assert_eq!(get.hits(), 1);
}

#[tokio::test]
async fn get_content_over_limit_skips_body_read() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/big.txt");
        then.status(200).header("content-length", LIMIT_PLUS_ONE);
    });
    let get = server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/big.txt");
        then.status(200).body("should not be read");
    });

    let error = client_for(&server)
        .get_content("demo-bucket", "big.txt")
        .await
        .unwrap_err();

    assert_eq!(error.code(), "LIMIT_EXCEEDED");
    assert_eq!(get.hits(), 0, "超限不得读取全文");
}

#[tokio::test]
async fn save_content_sends_if_match_and_preserves_headers() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200)
            .header("etag", "\"etag-1\"")
            .header("content-type", "text/plain")
            .header("cache-control", "max-age=60")
            .header("x-oss-meta-owner", "alice");
    });
    let put = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.txt")
            .header("x-oss-if-match", "\"etag-1\"")
            .header("content-type", "text/plain")
            .header("cache-control", "max-age=60")
            .header("x-oss-meta-owner", "alice")
            .body_contains("new content");
        then.status(200).header("etag", "\"etag-2\"");
    });

    let data = client_for(&server)
        .save_content("demo-bucket", "a.txt", "new content", false, None)
        .await
        .unwrap();

    assert_eq!(put.hits(), 1);
    assert_eq!(data["etag"], "\"etag-2\"");
}

#[tokio::test]
async fn save_content_uses_expected_etag_for_conditional_write() {
    let server = MockServer::start();
    // HEAD 返回 etag-current，但调用方提供的基准 etag-base 才是编辑时记录的
    // 最后确认云端版本——条件写必须以基准为准（服务端原子校验）。
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200).header("etag", "\"etag-current\"");
    });
    let put = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.txt")
            .header("x-oss-if-match", "\"etag-base\"");
        then.status(200).header("etag", "\"etag-new\"");
    });

    let data = client_for(&server)
        .save_content("demo-bucket", "a.txt", "changed", false, Some("etag-base"))
        .await
        .unwrap();

    assert_eq!(put.hits(), 1);
    assert_eq!(data["etag"], "\"etag-new\"");
}

#[tokio::test]
async fn save_content_blank_expected_etag_falls_back_to_head() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200).header("etag", "\"etag-head\"");
    });
    let put = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.txt")
            .header("x-oss-if-match", "\"etag-head\"");
        then.status(200);
    });

    client_for(&server)
        .save_content("demo-bucket", "a.txt", "changed", false, Some("  "))
        .await
        .unwrap();
    assert_eq!(put.hits(), 1);
}

#[tokio::test]
async fn get_content_marks_invalid_utf8_and_returns_base_info() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/bin.txt");
        then.status(200)
            .header("content-length", "4")
            .header("etag", "\"etag-1\"")
            .header("last-modified", "Wed, 16 Dec 2026 00:00:00 GMT")
            .header("content-type", "application/octet-stream");
    });
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/bin.txt");
        then.status(200).body(b"\xff\xfe\x00\x01");
    });

    let data = client_for(&server)
        .get_content("demo-bucket", "bin.txt")
        .await
        .unwrap();

    assert_eq!(data["utf8Valid"], false);
    assert_eq!(data["etag"], "etag-1");
    assert_eq!(data["contentType"], "application/octet-stream");
    assert_eq!(data["size"], 4);
}

#[tokio::test]
async fn save_object_as_creates_new_object() {
    let server = MockServer::start();
    let head = server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/new.json");
        then.status(404);
    });
    let put = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/new.json")
            .header("content-type", "application/json");
        then.status(200).header("etag", "\"etag-new\"");
    });

    let data = client_for(&server)
        .save_object_as(
            "demo-bucket",
            "new.json",
            "{}",
            Some("application/json"),
            false,
        )
        .await
        .unwrap();

    assert_eq!(head.hits(), 1);
    assert_eq!(put.hits(), 1);
    assert_eq!(data["etag"], "\"etag-new\"");
    assert_eq!(data["existed"], false);
}

#[tokio::test]
async fn save_object_as_existing_target_requires_overwrite() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/exists.txt");
        then.status(200).header("etag", "\"etag-1\"");
    });
    let put = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/exists.txt");
        then.status(200);
    });

    let error = client_for(&server)
        .save_object_as("demo-bucket", "exists.txt", "x", None, false)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CONFLICT");
    assert_eq!(put.hits(), 0, "未确认覆盖不得 PUT");

    let data = client_for(&server)
        .save_object_as("demo-bucket", "exists.txt", "x", None, true)
        .await
        .unwrap();
    assert_eq!(put.hits(), 1);
    assert_eq!(data["existed"], true);
}

#[tokio::test]
async fn save_content_conflict_maps_to_conflict() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200).header("etag", "\"etag-1\"");
    });
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/a.txt");
        then.status(412);
    });

    let error = client_for(&server)
        .save_content("demo-bucket", "a.txt", "changed", true, None)
        .await
        .unwrap_err();

    assert_eq!(error.code(), "CONFLICT");
}

#[tokio::test]
async fn save_content_keeps_gzip_for_normal_save() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200)
            .header("etag", "\"etag-1\"")
            .header("content-encoding", "gzip");
    });
    let put = server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/a.txt");
        then.status(200).header("etag", "\"etag-2\"");
    });
    let client = client_for(&server);
    let (_, headers) = client
        .head_object_detail("demo-bucket", "a.txt")
        .await
        .unwrap();
    assert_eq!(
        headers.get("content-encoding").map(String::as_str),
        Some("gzip"),
        "HEAD 响应头需保留 content-encoding"
    );

    client
        .save_content("demo-bucket", "a.txt", "plain", false, None)
        .await
        .unwrap();
    assert_eq!(put.hits(), 1);
}

#[tokio::test]
async fn code_save_drops_gzip_content_encoding() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/a.txt");
        then.status(200)
            .header("etag", "\"etag-1\"")
            .header("content-encoding", "gzip");
    });
    let with_encoding = server.mock(|when, then| {
        when.method(PUT)
            .path("/demo-bucket/a.txt")
            .header_exists("content-encoding");
        then.status(200);
    });
    server.mock(|when, then| {
        when.method(PUT).path("/demo-bucket/a.txt");
        then.status(200).header("etag", "\"etag-2\"");
    });

    client_for(&server)
        .save_content("demo-bucket", "a.txt", "code", true, None)
        .await
        .unwrap();
    assert_eq!(with_encoding.hits(), 0, "代码保存应去掉 gzip 编码");
}

#[tokio::test]
async fn image_returns_content_type_and_bytes() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/p.png");
        then.status(200)
            .header("content-length", "4")
            .header("content-type", "image/png");
    });
    server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/p.png");
        then.status(200).body(b"\x89PNG");
    });

    let data = client_for(&server)
        .get_image_base64_url("demo-bucket", "p.png")
        .await
        .unwrap();

    assert_eq!(data["ContentType"], "image/png");
    assert_eq!(data["Body"], serde_json::json!([137, 80, 78, 71]));
}

#[tokio::test]
async fn image_over_limit_is_rejected() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(Method::HEAD).path("/demo-bucket/big.png");
        then.status(200)
            .header("content-length", LIMIT_PLUS_ONE)
            .header("content-type", "image/png");
    });
    let get = server.mock(|when, then| {
        when.method(GET).path("/demo-bucket/big.png");
        then.status(200);
    });

    let error = client_for(&server)
        .get_image_base64_url("demo-bucket", "big.png")
        .await
        .unwrap_err();
    assert_eq!(error.code(), "LIMIT_EXCEEDED");
    assert_eq!(get.hits(), 0);
}
