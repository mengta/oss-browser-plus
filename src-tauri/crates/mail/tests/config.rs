use mail::config::{debug_redacted, is_valid_raw, load, validate, MailConfig, DEFAULT_PORT};
use serde_json::json;

#[test]
fn validate_accepts_well_formed() {
    assert!(validate(&json!({"host":"smtp.example.com","port":465,"secure":true})).is_ok());
    // port/secure 缺省合法
    assert!(validate(&json!({"host":"smtp.example.com"})).is_ok());
}

#[test]
fn validate_rejects_missing_host() {
    let error = validate(&json!({"port":465})).unwrap_err();
    assert_eq!(error.code(), "INVALID_ARG");
    assert!(error.to_string().contains("host"));
}

#[test]
fn validate_rejects_bad_port() {
    assert_eq!(
        validate(&json!({"host":"h","port":0})).unwrap_err().code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate(&json!({"host":"h","port":65536}))
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate(&json!({"host":"h","port":"x"}))
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
}

#[test]
fn validate_rejects_non_bool_secure() {
    assert_eq!(
        validate(&json!({"host":"h","secure":"yes"}))
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
}

#[test]
fn corrupt_config_falls_back_to_default_port() {
    let raw = "{ not json";
    assert!(!is_valid_raw(raw));
    let cfg = load(raw);
    assert_eq!(cfg.port, DEFAULT_PORT);
    assert_eq!(cfg.host, "");
}

#[test]
fn valid_config_loads_values() {
    let raw = r#"{"host":"smtp.example.com","port":587,"secure":false,"user":"u","password":"p"}"#;
    assert!(is_valid_raw(raw));
    let cfg = load(raw);
    assert_eq!(cfg.host, "smtp.example.com");
    assert_eq!(cfg.port, 587);
    assert!(!cfg.secure);
    assert_eq!(cfg.user, "u");
}

#[test]
fn debug_redacts_password() {
    let cfg = MailConfig {
        host: "h".to_string(),
        port: 465,
        secure: true,
        user: "u".to_string(),
        password: "super-secret".to_string(),
        from: "f".to_string(),
        to: "t".to_string(),
    };
    let text = debug_redacted(&cfg);
    assert!(!text.contains("super-secret"));
    assert!(text.contains("***"));
}
