use bridge::system::{
    release_notes_relative, validate_dialog_default_path, validate_dialog_properties,
    validate_external_url, validate_item_path, SelectedPathRegistry, DETECT_TIMEOUT,
    EMPTY_RELEASE_NOTES, RELEASE_NOTES_LANGS,
};

fn fixture_dir() -> String {
    if cfg!(windows) {
        "C:\\Users\\fixture".to_string()
    } else {
        "/tmp/fixture".to_string()
    }
}

fn fixture_path(name: &str) -> String {
    format!("{}/{}", fixture_dir().replace('\\', "/"), name)
}

fn traversal_path() -> &'static str {
    if cfg!(windows) {
        "C:\\Users\\..\\Windows"
    } else {
        "/tmp/../etc/passwd"
    }
}

#[test]
fn dialog_properties_outside_whitelist_are_rejected() {
    assert!(validate_dialog_properties(&[]).is_ok());
    assert!(validate_dialog_properties(&["openFile".into(), "multiSelections".into()]).is_ok());
    assert!(validate_dialog_properties(&["openDirectory".into()]).is_ok());
    assert_eq!(
        validate_dialog_properties(&["openFile".into(), "createDirectory".into()])
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
    assert_eq!(
        validate_dialog_properties(&["showHiddenFiles".into()])
            .unwrap_err()
            .code(),
        "INVALID_ARG"
    );
}

#[test]
fn dialog_default_path_with_parent_traversal_is_rejected() {
    assert!(validate_dialog_default_path(None).is_ok());
    assert!(validate_dialog_default_path(Some(&fixture_dir())).is_ok());
    assert_eq!(
        validate_dialog_default_path(Some(traversal_path()))
            .unwrap_err()
            .code(),
        "BAD_PATH"
    );
}

#[test]
fn only_http_urls_may_be_opened_externally() {
    assert!(validate_external_url("https://help.aliyun.com").is_ok());
    assert!(validate_external_url("http://example.com/path?q=1").is_ok());
    for blocked in [
        "file:///C:/Windows/win.ini",
        "javascript:alert(1)",
        "ftp://x",
        "mailto:a@b.c",
    ] {
        assert_eq!(
            validate_external_url(blocked).unwrap_err().code(),
            "INVALID_ARG",
            "{blocked}"
        );
    }
}

#[test]
fn show_in_folder_requires_absolute_path() {
    let absolute = fixture_path("a.txt");
    assert!(validate_item_path(&absolute).is_ok());
    assert_eq!(
        validate_item_path("a.txt").unwrap_err().code(),
        "INVALID_ARG"
    );
    assert_eq!(validate_item_path("").unwrap_err().code(), "INVALID_ARG");
    assert_eq!(
        validate_item_path(traversal_path()).unwrap_err().code(),
        "BAD_PATH"
    );
}

#[test]
fn release_notes_path_is_whitelisted_and_falls_back_to_placeholder() {
    assert_eq!(
        release_notes_relative("2.0.0", "zh-CN").unwrap(),
        "release-notes/2.0.0.zh-CN.md"
    );
    assert_eq!(RELEASE_NOTES_LANGS.len(), 3);
    assert_eq!(
        release_notes_relative("2.0", "zh-CN").unwrap_err().code(),
        "BAD_VERSION"
    );
    assert_eq!(
        release_notes_relative("2.0.0", "../x").unwrap_err().code(),
        "INVALID_ARG"
    );
    assert_eq!(
        release_notes_relative("../2.0.0", "zh-CN")
            .unwrap_err()
            .code(),
        "BAD_VERSION"
    );
    assert_eq!(EMPTY_RELEASE_NOTES, "暂无发布说明");
}

#[test]
fn selected_path_registry_grants_only_chosen_paths() {
    let registry = SelectedPathRegistry::new();
    assert!(registry.is_empty());
    let chosen = fixture_path("chosen.txt");
    let other = fixture_path("other.txt");
    registry.grant(&chosen).unwrap();
    assert!(registry.contains(&chosen));
    assert!(!registry.contains(&other));
    assert_eq!(registry.len(), 1);
    assert!(registry.grant("relative.txt").is_err());
    registry.clear();
    assert!(registry.is_empty());
}

#[test]
fn internal_endpoint_probe_uses_eight_second_budget() {
    assert_eq!(DETECT_TIMEOUT.as_secs(), 8);
}
