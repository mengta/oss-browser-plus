use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

fn client_with(server: &MockServer, custom_domain: Option<&str>) -> OssClient {
    let mut endpoint = EndpointConfig::new(server.address().to_string())
        .with_path_style(true)
        .with_secure(false)
        .with_bucket("demo-bucket");
    if let Some(domain) = custom_domain {
        endpoint = endpoint.with_custom_domain(domain);
    }
    OssClient::new(
        HttpClient::new(HttpConfig::default()).unwrap(),
        OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
        endpoint,
    )
}

#[test]
fn signature_url_contains_required_parameters() {
    let server = MockServer::start();
    let url = client_with(&server, None)
        .signature_url("dir/a.txt", 3600, None)
        .unwrap();

    assert!(url.starts_with("http://127.0.0.1:"), "url={url}");
    assert!(url.contains("/demo-bucket/dir/a.txt?"));
    assert!(url.contains("OSSAccessKeyId=LTAI-FIXTURE-ACCESS"));
    assert!(url.contains("&Expires="));
    assert!(url.contains("&Signature="));

    let expires: u64 = url
        .split("Expires=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!((expires as i64 - (now as i64 + 3600)).abs() <= 5);
}

#[test]
fn expiry_out_of_range_is_rejected() {
    let server = MockServer::start();
    let client = client_with(&server, None);

    assert_eq!(
        client.signature_url("a.txt", 0, None).unwrap_err().code(),
        "INVALID_ARG"
    );
    assert_eq!(
        client
            .signature_url("a.txt", 7 * 24 * 3600 + 1, None)
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert!(client.signature_url("a.txt", 1, None).is_ok());
    assert!(client.signature_url("a.txt", 7 * 24 * 3600, None).is_ok());
}

#[test]
fn process_is_signed_and_encoded_in_url() {
    let server = MockServer::start();
    let client = client_with(&server, None);

    let plain = client.signature_url("p.png", 3600, None).unwrap();
    let processed = client
        .signature_url("p.png", 3600, Some("image/quality,q_10"))
        .unwrap();

    assert!(processed.contains("x-oss-process=image%2Fquality%2Cq_10"));
    assert_ne!(plain, processed, "process 应参与签名");
}

#[test]
fn custom_domain_replaces_host() {
    let server = MockServer::start();
    let url = client_with(&server, Some("cdn.example.com"))
        .signature_url("a.txt", 60, None)
        .unwrap();

    assert!(url.starts_with("http://cdn.example.com/"), "url={url}");
    assert!(url.contains("/demo-bucket/a.txt"), "资源串仍含 bucket");
}

#[test]
fn default_expires_is_60_seconds() {
    let server = MockServer::start();
    let client = client_with(&server, None);
    let url = client.signature_url("a.txt", 60, None).unwrap();
    let expires: u64 = url
        .split("Expires=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(expires >= now + 55 && expires <= now + 65);
}
#[test]
fn virtual_host_url_places_bucket_in_host() {
    let endpoint = EndpointConfig::new("oss-cn-shanghai.aliyuncs.com")
        .with_secure(true)
        .with_bucket("rwf_sync");
    let client = OssClient::new(
        HttpClient::new(HttpConfig::default()).unwrap(),
        OssCredentials::new("LTAI-FIXTURE-ACCESS", "LTAI-FIXTURE-SECRET"),
        endpoint,
    );
    let url = client.signature_url("test_auth.txt", 3600, None).unwrap();
    assert!(
        url.starts_with("https://rwf_sync.oss-cn-shanghai.aliyuncs.com/test_auth.txt?"),
        "url={url}"
    );
    assert!(
        !url.contains(".com/rwf_sync/test_auth.txt"),
        "bucket 不应在路径: {url}"
    );
}
