use std::path::{Path, PathBuf};

use credential::encode;
use migrator::apply::{apply_plan, migrate_value, ApplyOptions, EnvelopeCodec};
use migrator::Ledger;

struct FakeCodec {
    dek: Vec<u8>,
    available: bool,
}

impl EnvelopeCodec for FakeCodec {
    fn keyring_available(&self) -> bool {
        self.available
    }

    fn dek(&self) -> Option<Vec<u8>> {
        Some(self.dek.clone())
    }
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test/fixtures/legacy-userdata")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oss-browser-apply-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn options<'a>(
    root: &'a Path,
    legacy_home: &'a Path,
    app_data: &'a Path,
    ledger: &'a Path,
) -> ApplyOptions<'a> {
    ApplyOptions {
        user_data: root,
        legacy_home,
        app_data,
        ledger_path: ledger,
        now_ms: 1_700_000_000_000,
    }
}

fn codec() -> FakeCodec {
    FakeCodec {
        dek: vec![7u8; 32],
        available: true,
    }
}

#[test]
fn sample_apply_writes_targets_and_ledger() {
    let root = fixture_root();
    let app_data = temp_dir("sample");
    let ledger_path = app_data.join("migration-ledger.json");
    let mut events = Vec::new();
    let home = root.join("home");

    let report = apply_plan(
        &options(&root, &home, &app_data, &ledger_path),
        &codec(),
        &mut |event| events.push(event.clone()),
    )
    .expect("apply");

    assert!(report.done >= 4, "report={report:?}");
    assert_eq!(report.failed, 0);
    assert!(app_data.join("settings.json").exists());
    assert!(app_data.join("auth.json").exists());
    assert!(app_data.join("mail.json").exists());
    assert!(app_data.join("enc-dek").exists());
    assert!(app_data.join("ak-history.enc").exists());

    let settings = std::fs::read_to_string(app_data.join("settings.json")).unwrap();
    assert!(settings.contains("legacyMirror"));

    let auth = std::fs::read_to_string(app_data.join("auth.json")).unwrap();
    assert!(
        !auth.contains("LTAI-FIXTURE-XXXXXXXXXXX"),
        "不得出现明文凭证"
    );
    assert!(auth.contains("auth-info"));

    assert!(events.iter().any(|event| event.phase == "done"));
    assert!(events.iter().all(|event| event.total == 7));

    let ledger = Ledger::load(&ledger_path);
    assert!(ledger.counts().0 >= 4);

    std::fs::remove_dir_all(&app_data).unwrap();
}

#[test]
fn second_apply_is_idempotent() {
    let root = fixture_root();
    let app_data = temp_dir("idempotent");
    let ledger_path = app_data.join("migration-ledger.json");
    let home = root.join("home");

    let first = apply_plan(
        &options(&root, &home, &app_data, &ledger_path),
        &codec(),
        &mut |_| {},
    )
    .expect("first");
    let snapshot: Vec<(String, String)> = [
        "settings.json",
        "auth.json",
        "mail.json",
        "ak-history.enc",
        "enc-dek",
    ]
    .iter()
    .filter_map(|name| {
        std::fs::read_to_string(app_data.join(name))
            .ok()
            .map(|content| (name.to_string(), content))
    })
    .collect();

    let second = apply_plan(
        &options(&root, &home, &app_data, &ledger_path),
        &codec(),
        &mut |_| {},
    )
    .expect("second");
    assert_eq!(second.done, 0, "第二次不应重复写入");
    assert!(second.skipped >= first.done);
    assert_eq!(second.failed, 0);

    for (name, content) in snapshot {
        assert_eq!(
            std::fs::read_to_string(app_data.join(&name)).unwrap(),
            content
        );
    }

    std::fs::remove_dir_all(&app_data).unwrap();
}

#[test]
fn conflict_backs_up_previous_target() {
    let root = fixture_root();
    let app_data = temp_dir("conflict");
    let ledger_path = app_data.join("migration-ledger.json");
    let home = root.join("home");
    std::fs::write(app_data.join("settings.json"), "old-content").unwrap();

    let report = apply_plan(
        &options(&root, &home, &app_data, &ledger_path),
        &codec(),
        &mut |_| {},
    )
    .expect("apply");

    assert!(!report.conflicts.is_empty(), "应产生冲突备份");
    let backup = &report.conflicts[0];
    assert!(backup.contains(".conflict-"));
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "old-content");
    assert_ne!(
        std::fs::read_to_string(app_data.join("settings.json")).unwrap(),
        "old-content"
    );

    std::fs::remove_dir_all(&app_data).unwrap();
}

#[test]
fn write_failure_marks_failed_without_touching_legacy() {
    let root = fixture_root();
    let dir = temp_dir("readonly");
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, b"x").unwrap();
    let ledger_path = dir.join("ledger.json");
    let home = root.join("home");

    let before = std::fs::read(root.join("home").join("upprog_probe2.json")).unwrap();
    let report = apply_plan(
        &options(&root, &home, &blocked, &ledger_path),
        &codec(),
        &mut |_| {},
    )
    .expect("apply");

    assert!(report.failed >= 1, "写入失败项应计入 failed");
    assert_eq!(report.done, 0);
    assert_eq!(
        std::fs::read(root.join("home").join("upprog_probe2.json")).unwrap(),
        before,
        "旧数据不得改动"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn migrate_value_keeps_modern_envelopes_and_reencrypts_plaintext() {
    let codec = codec();

    let v2 = encode("secret-payload", &codec.dek, true).unwrap();
    assert_eq!(migrate_value(&v2, &codec).unwrap(), v2, "v2 原样搬迁");

    let migrated = migrate_value("plain-mail-json", &codec).unwrap();
    assert!(migrated.starts_with("enc:v2:"), "v0 应重加密为 v2");
    assert!(!migrated.contains("plain-mail-json"));

    assert_eq!(
        migrate_value("enc:v2:AAAA", &codec).as_deref(),
        Some("enc:v2:AAAA"),
        "v2 密文原样搬迁（不重加密、不校验内容）"
    );
}
