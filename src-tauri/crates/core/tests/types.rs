use std::path::PathBuf;

use osb_core::envelope::{Envelope, ErrEnvelope};
use osb_core::errors::AppError;
use osb_core::PathGuard;
use serde_json::json;

#[test]
fn error_codes_match_baseline() {
    let cases: Vec<(AppError, &str)> = vec![
        (AppError::Unavailable("x".into()), "UNAVAILABLE"),
        (AppError::InvalidArg("x".into()), "INVALID_ARG"),
        (AppError::Internal("x".into()), "INTERNAL"),
        (AppError::Timeout("x".into()), "TIMEOUT"),
        (AppError::NotFound("x".into()), "NOT_FOUND"),
        (AppError::Io("x".into()), "IO"),
        (AppError::Network("x".into()), "NETWORK"),
        (AppError::Checksum("x".into()), "CHECKSUM"),
        (AppError::PartialFailure("x".into()), "PARTIAL_FAILURE"),
        (AppError::BadVersion("x".into()), "BAD_VERSION"),
        (AppError::BadPath("x".into()), "BAD_PATH"),
        (AppError::PackageMissing("x".into()), "PACKAGE_MISSING"),
        (AppError::Smtp("x".into()), "SMTP_ERROR"),
        (
            AppError::InvalidAccessKeyId("x".into()),
            "InvalidAccessKeyId",
        ),
        (AppError::Conflict("x".into()), "CONFLICT"),
        (AppError::LimitExceeded("x".into()), "LIMIT_EXCEEDED"),
        (AppError::NoPermission("x".into()), "NO_PERMISSION"),
    ];
    for (error, expected) in cases {
        assert_eq!(error.code(), expected);
    }
}

#[test]
fn envelope_keeps_null_data_for_failed_crypto() {
    let envelope: Envelope<Option<String>> = Envelope::ok(None);
    assert_eq!(
        serde_json::to_value(&envelope).unwrap(),
        json!({"ok": true, "data": null})
    );

    let envelope: Envelope<Option<String>> = Envelope::ok(Some("v2:ct".into()));
    assert_eq!(
        serde_json::to_value(&envelope).unwrap(),
        json!({"ok": true, "data": "v2:ct"})
    );
}

#[test]
fn envelope_error_fields_match_ts_contract() {
    let error = ErrEnvelope::new("InvalidAccessKeyId", "bad key")
        .with_request_id("rid-1")
        .with_ec_code("ec-1")
        .with_host_id("host-1")
        .with_status_code(403);
    let envelope: Envelope<()> = Envelope::err(error);
    assert_eq!(
        serde_json::to_value(&envelope).unwrap(),
        json!({
            "ok": false,
            "code": "InvalidAccessKeyId",
            "message": "bad key",
            "requestId": "rid-1",
            "ecCode": "ec-1",
            "hostId": "host-1",
            "statusCode": 403
        })
    );

    let minimal: Envelope<()> = Envelope::from_error(&AppError::Timeout("slow".into()));
    assert_eq!(
        serde_json::to_value(&minimal).unwrap(),
        json!({"ok": false, "code": "TIMEOUT", "message": "timeout: slow"})
    );
}

#[test]
fn path_guard_rejects_traversal_outside_root_and_relative() {
    let root: PathBuf = std::env::temp_dir().join("osb-pathguard-root");
    let guard = PathGuard::new(vec![root.clone()]);

    assert!(guard.check("../x").is_err());
    assert!(guard.check("C:\\Windows\\System32\\cmd.exe").is_err());
    assert!(guard.check("relative/path.txt").is_err());
    assert!(guard.check("").is_err());

    let allowed = root.join("dir").join("a.txt");
    assert_eq!(guard.check(&allowed.to_string_lossy()).unwrap(), allowed);

    let traversal = format!("{}\\..\\evil.txt", root.display());
    assert!(guard.check(&traversal).is_err());
}
