use std::fs;
use std::path::PathBuf;

use storage::favorites::{FavoritesStore, FAVORITES_LIMIT};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-favorites-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn accounts_are_isolated() {
    let dir = temp_dir("isolation");
    let store = FavoritesStore::new(&dir);

    assert_eq!(store.read("alice").unwrap(), "");
    store.write("alice", r#"["a"]"#).unwrap();
    store.write("bob", r#"["b"]"#).unwrap();

    assert_eq!(store.read("alice").unwrap(), r#"["a"]"#);
    assert_eq!(store.read("bob").unwrap(), r#"["b"]"#);
    assert!(dir.join("fav_alice.json").exists());
    assert!(dir.join("fav_bob.json").exists());

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rejects_501_items_and_keeps_previous_content() {
    let dir = temp_dir("limit");
    let store = FavoritesStore::new(&dir);
    store.write("alice", r#"["keep"]"#).unwrap();

    let too_many = format!(
        "[{}]",
        (0..=FAVORITES_LIMIT)
            .map(|index| format!("\"item-{index}\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    let error = store.write("alice", &too_many).expect_err("501 条应拒绝");
    assert_eq!(error.code(), "LIMIT_EXCEEDED");
    assert_eq!(store.read("alice").unwrap(), r#"["keep"]"#);

    let exactly = format!(
        "[{}]",
        (0..FAVORITES_LIMIT)
            .map(|index| format!("\"{index}\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    store.write("alice", &exactly).unwrap();

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn username_with_path_separator_or_dotdot_is_rejected() {
    let dir = temp_dir("username");
    let store = FavoritesStore::new(&dir);

    for username in ["", "a/b", "a\\b", "..", "a..b"] {
        assert!(store.read(username).is_err(), "username={username:?}");
        assert!(
            store.write(username, "[]").is_err(),
            "username={username:?}"
        );
    }

    fs::remove_dir_all(&dir).unwrap();
}
