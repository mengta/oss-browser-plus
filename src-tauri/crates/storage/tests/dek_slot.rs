use std::fs;
use std::path::PathBuf;

use credential::dek::DekSlotStore;
use storage::dek_slot::FileDekSlot;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-dek-slot-{tag}-{}-{}",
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
fn read_returns_none_for_missing_file() {
    let dir = temp_dir("missing");
    let slot = FileDekSlot::new(dir.join("enc-dek"));
    assert!(slot.read().is_none());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn write_then_read_roundtrip_creates_parent() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("nested").join("enc-dek");
    let slot = FileDekSlot::new(&path);

    assert!(slot.write("dek:p:abc"));
    assert_eq!(slot.read().as_deref(), Some("dek:p:abc"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "dek:p:abc");

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn write_failure_returns_false() {
    let dir = temp_dir("failure");
    let blocker = dir.join("blocker");
    fs::write(&blocker, b"x").unwrap();

    let slot = FileDekSlot::new(blocker.join("enc-dek"));
    assert!(!slot.write("dek:p:abc"));

    fs::remove_dir_all(&dir).unwrap();
}
