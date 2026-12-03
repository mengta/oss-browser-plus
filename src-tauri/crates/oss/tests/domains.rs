use httpmock::prelude::*;
use oss::client::{OssClient, OssCredentials};
use oss::domains::ACCELERATE_DOMAINS;
use oss::endpoint::EndpointConfig;
use oss::http::{HttpClient, HttpConfig};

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

#[tokio::test]
async fn list_all_custom_domains_reads_cname_blocks() {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("cname");
        then.status(200).body(
            r#"<?xml version="1.0"?><CnameConfiguration>
                <Cname><Domain>a.example.com</Domain></Cname>
                <Cname><Domain>b.example.com</Domain></Cname>
            </CnameConfiguration>"#,
        );
    });

    let domains = client_for(&server)
        .list_all_custom_domains("demo-bucket")
        .await
        .unwrap();
    assert_eq!(domains, vec!["a.example.com", "b.example.com"]);
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn list_all_custom_domains_empty() {
    let server = MockServer::start();
    server.mock(|when, then| {
        when.method(GET)
            .path("/demo-bucket")
            .query_param_exists("cname");
        then.status(200)
            .body(r#"<?xml version="1.0"?><CnameConfiguration></CnameConfiguration>"#);
    });

    let domains = client_for(&server)
        .list_all_custom_domains("demo-bucket")
        .await
        .unwrap();
    assert!(domains.is_empty());
}

#[test]
fn accelerate_domains_constant() {
    assert_eq!(ACCELERATE_DOMAINS.len(), 2);
    assert_eq!(ACCELERATE_DOMAINS[0], "oss-accelerate.aliyuncs.com");
    assert_eq!(
        ACCELERATE_DOMAINS[1],
        "oss-accelerate-overseas.aliyuncs.com"
    );
}
