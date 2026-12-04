use oss::provider::ProviderKind;

#[test]
fn provider_ids_and_defaults() {
    assert_eq!(ProviderKind::default(), ProviderKind::AliyunOss);
    for provider in [
        ProviderKind::AliyunOss,
        ProviderKind::TencentCos,
        ProviderKind::AwsS3,
    ] {
        assert_eq!(ProviderKind::from_id(provider.id()).unwrap(), provider);
    }
    assert_eq!(
        ProviderKind::from_id("cos").unwrap(),
        ProviderKind::TencentCos
    );
    assert_eq!(ProviderKind::from_id("s3").unwrap(), ProviderKind::AwsS3);
    assert_eq!(
        ProviderKind::from_id("unknown").unwrap_err().code(),
        "INVALID_ARG"
    );
}

#[test]
fn provider_endpoints_cover_overseas_regions() {
    assert_eq!(
        ProviderKind::TencentCos.region_endpoint("ap-singapore"),
        "cos.ap-singapore.myqcloud.com"
    );
    assert_eq!(
        ProviderKind::AwsS3.region_endpoint("eu-west-1"),
        "s3.eu-west-1.amazonaws.com"
    );
    assert_eq!(
        ProviderKind::AliyunOss.region_endpoint("oss-ap-southeast-1"),
        "oss-ap-southeast-1.aliyuncs.com"
    );
}

#[test]
fn provider_capability_matrix_matches_registry() {
    let cos = ProviderKind::TencentCos.capabilities();
    assert!(cos.sts);
    assert!(!cos.request_payer);
    assert!(!cos.transfer_accelerate);
    assert!(!cos.custom_domain);
    assert!(!cos.symlink);

    let s3 = ProviderKind::AwsS3.capabilities();
    assert!(s3.sts);
    assert!(s3.request_payer);
    assert!(s3.transfer_accelerate);
    assert!(s3.custom_domain);
    assert!(!s3.symlink);

    let oss = ProviderKind::AliyunOss.capabilities();
    assert!(oss.symlink && oss.image_process && oss.private_link);
}

#[test]
fn provider_headers_and_prefixes() {
    assert_eq!(ProviderKind::TencentCos.meta_prefix(), "x-cos-meta-");
    assert_eq!(ProviderKind::AwsS3.meta_prefix(), "x-amz-meta-");
    assert_eq!(
        ProviderKind::TencentCos.security_token_header(),
        "x-cos-security-token"
    );
    assert_eq!(
        ProviderKind::AwsS3.copy_source_header().unwrap(),
        "x-amz-copy-source"
    );
    assert_eq!(
        ProviderKind::TencentCos.storage_class_header().unwrap(),
        "x-cos-storage-class"
    );
    assert_eq!(
        ProviderKind::AwsS3.restore_header().unwrap(),
        "x-amz-restore"
    );
}

#[test]
fn region_from_endpoint_round_trip() {
    assert_eq!(
        ProviderKind::TencentCos
            .region_from_endpoint("cos.ap-guangzhou.myqcloud.com")
            .as_deref(),
        Some("ap-guangzhou")
    );
    assert_eq!(
        ProviderKind::AwsS3
            .region_from_endpoint("s3.us-east-1.amazonaws.com")
            .as_deref(),
        Some("us-east-1")
    );
    assert_eq!(
        ProviderKind::AliyunOss
            .region_from_endpoint("oss-cn-hangzhou.aliyuncs.com")
            .as_deref(),
        Some("cn-hangzhou")
    );
}
