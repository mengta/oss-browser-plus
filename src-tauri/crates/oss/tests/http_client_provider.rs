use std::collections::BTreeMap;

use oss::client::{OssClient, OssCredentials};
use oss::endpoint::{build_url, host, EndpointConfig};
use oss::http::{HttpClient, HttpConfig};
use oss::provider::ProviderKind;

#[test]
fn cos_virtual_host_and_path_style() {
    let query = BTreeMap::new();
    let virtual_host = EndpointConfig::new("cos.ap-guangzhou.myqcloud.com")
        .with_bucket("demo-1250000000")
        .with_provider(ProviderKind::TencentCos);
    assert_eq!(
        build_url(&virtual_host, Some("dir/a.txt"), &query),
        "https://demo-1250000000.cos.ap-guangzhou.myqcloud.com/dir/a.txt"
    );

    let path_style = EndpointConfig::new("cos.ap-singapore.myqcloud.com")
        .with_bucket("demo-1250000000")
        .with_path_style(true)
        .with_provider(ProviderKind::TencentCos);
    assert_eq!(
        host(&path_style),
        "cos.ap-singapore.myqcloud.com",
        "path-style keeps bucket out of host"
    );
}

#[test]
fn s3_region_accelerate_and_custom_domain() {
    let query = BTreeMap::new();
    let region = EndpointConfig::new("s3.eu-west-1.amazonaws.com")
        .with_bucket("demo")
        .with_provider(ProviderKind::AwsS3);
    assert_eq!(
        build_url(&region, Some("a.txt"), &query),
        "https://demo.s3.eu-west-1.amazonaws.com/a.txt"
    );

    let accelerate = EndpointConfig::new("s3.us-east-1.amazonaws.com")
        .with_bucket("demo")
        .with_accelerate(true)
        .with_provider(ProviderKind::AwsS3);
    assert_eq!(host(&accelerate), "demo.s3-accelerate.amazonaws.com");

    let custom = EndpointConfig::new("s3.us-east-1.amazonaws.com")
        .with_bucket("demo")
        .with_custom_domain("cdn.example.com")
        .with_provider(ProviderKind::AwsS3);
    assert_eq!(host(&custom), "cdn.example.com");
    assert_eq!(
        build_url(&custom, Some("a.txt"), &query),
        "https://cdn.example.com/demo/a.txt"
    );
}

#[test]
fn oss_defaults_remain_unchanged() {
    let query = BTreeMap::new();
    let cfg = EndpointConfig::new("oss-cn-hangzhou.aliyuncs.com").with_bucket("demo");
    assert_eq!(cfg.provider, ProviderKind::AliyunOss);
    assert_eq!(
        build_url(&cfg, Some("a.txt"), &query),
        "https://demo.oss-cn-hangzhou.aliyuncs.com/a.txt"
    );
}
#[test]
fn s3_dotted_bucket_falls_back_to_path_style() {
    let http = HttpClient::new(HttpConfig::default()).unwrap();
    let endpoint = EndpointConfig::new("s3.us-east-1.amazonaws.com")
        .with_provider(ProviderKind::AwsS3)
        .with_region("us-east-1");
    let client = OssClient::with_provider(
        http,
        OssCredentials::new("AK", "SK"),
        endpoint,
        ProviderKind::AwsS3,
    );
    let bucket = client.for_bucket("my.bucket");
    assert_eq!(bucket.endpoint().provider, ProviderKind::AwsS3);
    assert_eq!(host(bucket.endpoint()), "s3.us-east-1.amazonaws.com");
    assert_eq!(
        build_url(bucket.endpoint(), Some("a.txt"), &BTreeMap::new()),
        "https://s3.us-east-1.amazonaws.com/my.bucket/a.txt"
    );
}
