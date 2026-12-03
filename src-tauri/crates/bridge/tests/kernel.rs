use std::time::Duration;

use bridge::{registry, timeout, validate, AccountCtx, TimeoutClass};
use serde_json::json;

#[test]
fn unregistered_method_is_unavailable() {
    let error = registry::require("oss", "notExists").unwrap_err();
    assert_eq!(error.code(), "UNAVAILABLE");
    assert!(registry::find("oss", "listFiles").is_some());
    assert!(registry::by_command("oss_list_files").is_some());
    assert_eq!(bridge::count(), 121);
}

#[test]
fn invalid_arguments_are_rejected() {
    assert_eq!(
        validate::require_range("concurrency", 99, 1, 10)
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate::require_non_empty("bucket", "   ")
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate::require_one_of("acl", "public", &["private", "public-read"])
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate::require_absolute_no_traversal("path", "../x")
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate::require_http_url("url", "javascript:alert(1)")
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate::require_version("version", "2.0")
            .unwrap_err()
            .code(),
        "BAD_VERSION"
    );
    #[cfg(windows)]
    assert!(validate::require_absolute_no_traversal("path", "C:\\Users\\fixture\\a.txt").is_ok());
    #[cfg(not(windows))]
    assert!(validate::require_absolute_no_traversal("path", "/tmp/fixture/a.txt").is_ok());
}

#[test]
fn timeout_classes_match_ipc_contract() {
    assert_eq!(timeout::duration_for(TimeoutClass::None), None);
    assert_eq!(
        timeout::duration_for(TimeoutClass::Default),
        Some(Duration::from_secs(8))
    );
    assert_eq!(
        timeout::duration_for(TimeoutClass::Dialog),
        Some(Duration::from_secs(60))
    );
    assert_eq!(
        timeout::duration_for(TimeoutClass::Mail),
        Some(Duration::from_secs(20))
    );

    assert_eq!(
        registry::timeout_class("transfer", "createUpload"),
        TimeoutClass::None
    );
    assert_eq!(
        registry::timeout_class("system", "showOpenDialog"),
        TimeoutClass::Dialog
    );
    assert_eq!(registry::timeout_class("mail", "send"), TimeoutClass::Mail);
    assert_eq!(
        registry::timeout_class("oss", "listFiles"),
        TimeoutClass::Default
    );
}

#[test]
fn panic_maps_to_internal_and_process_survives() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let failed = bridge::panic::catch(|| panic!("boom"));
    let passed = bridge::panic::catch(|| 7);
    std::panic::set_hook(hook);

    assert_eq!(failed.unwrap_err().code(), "INTERNAL");
    assert_eq!(passed.unwrap(), 7);
}

#[test]
fn account_ctx_normalizes_legacy_and_new_fields() {
    let legacy = AccountCtx::from_value(&json!({
        "accessKeyId": "LTAI-FIXTURE-0001",
        "accessKeySecret": "fixture-secret",
        "requestpaystatus": "YES",
        "listObjectNum": null,
        "endpoint": "oss-cn-hangzhou.aliyuncs.com"
    }))
    .unwrap();
    assert!(legacy.request_payer);
    assert_eq!(legacy.connect_timeout, 60_000);
    assert_eq!(legacy.list_object_num, None);

    let modern = AccountCtx::from_value(&json!({
        "accessKeyId": "LTAI-FIXTURE-0002",
        "accessKeySecret": "fixture-secret",
        "requestPayer": false,
        "connectTimeout": 5000,
        "listObjectNum": 500,
        "customDomain": "cdn.example.com"
    }))
    .unwrap();
    assert!(!modern.request_payer);
    assert_eq!(modern.connect_timeout, 5000);
    assert_eq!(modern.list_object_num, Some(500));
    assert_eq!(
        modern.bucket_endpoint("bucket", "oss.aliyuncs.com"),
        "https://bucket.cdn.example.com"
    );

    assert!(AccountCtx::from_value(&json!({"accessKeyId": "", "accessKeySecret": "x"})).is_err());
    assert!(AccountCtx::from_value(
        &json!({"accessKeyId": "k", "accessKeySecret": "s", "listObjectNum": 5000})
    )
    .is_err());
}
