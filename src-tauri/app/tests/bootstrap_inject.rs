use app::bootstrap_inject::{
    default_config_path, BootstrapSnapshot, BOOTSTRAP_KEY, DEFAULT_LOGO, RELEASE_NOTES_URL,
    UPGRADE_URL,
};
use serde_json::Value;

fn fixture() -> BootstrapSnapshot {
    BootstrapSnapshot::new(
        "oss-browser-plus",
        "2.0.0",
        "OSS Browser Plus",
        "C:\\Users\\fixture\\AppData\\Roaming\\oss-browser-plus",
        false,
    )
}

#[test]
fn snapshot_contains_all_renderer_fields() {
    let value: Value = serde_json::from_str(&fixture().to_json()).unwrap();
    for key in [
        "appId",
        "appVersion",
        "appTitle",
        "logo",
        "aboutHtml",
        "configPath",
        "releaseNotesUrl",
        "upgradeUrl",
        "locales",
        "platform",
        "isDev",
    ] {
        assert!(value.get(key).is_some(), "missing field {key}");
    }
    assert_eq!(value["releaseNotesUrl"], RELEASE_NOTES_URL);
    assert_eq!(value["upgradeUrl"], UPGRADE_URL);
    assert_eq!(value["logo"], DEFAULT_LOGO);
    assert_eq!(value["isDev"], false);
    assert!(value["locales"].is_object());
}

#[test]
fn script_injects_window_snapshot() {
    let snapshot = fixture();
    let script = snapshot.build_script();
    let prefix = format!("window.{BOOTSTRAP_KEY} = ");
    assert!(script.starts_with(&prefix));
    assert!(script.ends_with(';'));

    let payload = script
        .strip_prefix(&prefix)
        .unwrap()
        .strip_suffix(';')
        .unwrap();
    let value: Value = serde_json::from_str(payload).unwrap();
    assert_eq!(value["appTitle"], "OSS Browser Plus");
    assert_eq!(value["appVersion"], "2.0.0");
}

#[test]
fn snapshot_roundtrips_and_is_platform_aware() {
    let snapshot = fixture();
    let parsed = BootstrapSnapshot::from_json(&snapshot.to_json()).unwrap();
    assert_eq!(parsed, snapshot);
    assert!(!snapshot.platform.is_empty());
    assert!(["win32", "darwin", "linux"].contains(&snapshot.platform.as_str()));
    assert!(snapshot.config_path.ends_with("oss-browser-plus"));
}

#[test]
fn config_path_defaults_to_home_directory() {
    let path = default_config_path(Some(std::path::PathBuf::from("C:\\Users\\fixture")));
    assert!(path.ends_with("oss-browser-plus"));
}
