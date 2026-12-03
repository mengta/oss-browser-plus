use serde_json::json;
use storage::settings::{numeric_bounds, validate, Settings};

const CASES: [(&str, i64); 8] = [
    ("maxUploadJobCount", 3),
    ("maxDownloadJobCount", 1),
    ("uploadPartSize", 10),
    ("downloadConcurrecyPartSize", 5),
    ("uploadAndDownloadRetryTimes", 5),
    ("listObjectNum", 500),
    ("historiesLength", 100),
    ("connectTimeout", 60000),
];

#[test]
fn defaults_match_renderer_settings() {
    let settings = Settings::defaults();
    for (key, value) in CASES {
        assert_eq!(settings.get(key).unwrap(), &json!(value), "key={key}");
    }
    assert_eq!(settings.get("getRequestPayStatus").unwrap(), &json!("NO"));
    assert_eq!(settings.get("logLevel").unwrap(), &json!("info"));
}

#[test]
fn bounds_accept_edges_and_reject_outliers() {
    let mut settings = Settings::defaults();
    for (key, default) in CASES {
        let (min, upper) = numeric_bounds(key).unwrap();
        assert!(default >= min && default <= upper, "default {key}");
        assert!(settings.set(key, json!(min)).is_ok(), "min {key}");
        assert!(settings.set(key, json!(upper)).is_ok(), "max {key}");
        assert!(settings.set(key, json!(upper + 1)).is_err(), "max+1 {key}");
        assert!(settings.set(key, json!(min - 1)).is_err(), "min-1 {key}");
        assert_eq!(
            settings.get(key).unwrap(),
            &json!(upper),
            "保留合法值 {key}"
        );
    }
}

#[test]
fn invalid_values_keep_previous_value_and_unknown_keys_are_rejected() {
    let mut settings = Settings::defaults();
    let error = settings
        .set("maxUploadJobCount", json!(99))
        .expect_err("并发 99 越界");
    assert_eq!(error.code(), "INVALID_ARG");
    assert_eq!(settings.get("maxUploadJobCount").unwrap(), &json!(3));

    assert!(settings.set("maxUploadJobCount", json!("3")).is_err());
    assert!(settings.set("unknownKey", json!(1)).is_err());
    assert!(settings.set("getRequestPayStatus", json!("maybe")).is_err());
    assert!(settings.set("logLevel", json!("verbose")).is_err());
    assert!(settings.set("getRequestPayStatus", json!("YES")).is_ok());
    assert!(settings.set("logLevel", json!("debug")).is_ok());
}

#[test]
fn legacy_mirror_contains_old_keys() {
    let mut settings = Settings::defaults();
    settings
        .set("downloadConcurrecyPartSize", json!(7))
        .unwrap();
    settings
        .set("uploadAndDownloadRetryTimes", json!(8))
        .unwrap();
    settings.set("getRequestPayStatus", json!("YES")).unwrap();

    let json_value = settings.to_json();
    let mirror = &json_value["legacyMirror"];
    assert_eq!(mirror["downloadConcurrencyPart"], json!(7));
    assert_eq!(mirror["retryTimes"], json!(8));
    assert_eq!(mirror["requestPayer"], json!(true));
    assert_eq!(json_value["downloadConcurrecyPartSize"], json!(7));
}

#[test]
fn repeated_upsert_keeps_last_value_only() {
    let mut settings = Settings::defaults();
    for value in [3, 4, 5, 6, 7] {
        settings.set("maxUploadJobCount", json!(value)).unwrap();
    }
    let rendered = serde_json::to_string(&settings.to_json()).unwrap();
    assert_eq!(settings.get("maxUploadJobCount").unwrap(), &json!(7));
    assert_eq!(rendered.matches("\"maxUploadJobCount\"").count(), 1);
}

#[test]
fn from_json_falls_back_to_defaults_for_invalid_values() {
    let parsed = Settings::from_json(&json!({
        "maxUploadJobCount": 99,
        "uploadPartSize": 50,
        "logLevel": "verbose",
        "legacyMirror": { "retryTimes": 99 }
    }));
    assert_eq!(parsed.get("maxUploadJobCount").unwrap(), &json!(3));
    assert_eq!(parsed.get("uploadPartSize").unwrap(), &json!(50));
    assert_eq!(parsed.get("logLevel").unwrap(), &json!("info"));
}

#[test]
fn save_and_load_roundtrip() {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-settings-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    let path = dir.join("settings.json");

    let mut settings = Settings::defaults();
    settings.set("listObjectNum", json!(600)).unwrap();
    settings.save(&path).unwrap();

    let loaded = Settings::load(&path);
    assert_eq!(loaded.get("listObjectNum").unwrap(), &json!(600));
    assert_eq!(loaded, settings);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn validate_rejects_non_numeric_and_unknown_types() {
    assert!(validate("maxUploadJobCount", &json!(3)));
    assert!(!validate("maxUploadJobCount", &json!(3.5)));
    assert!(!validate("notAKey", &json!(1)));
    assert!(validate("logLevel", &json!("warn")));
    assert!(!validate("logLevel", &json!(1)));
}
