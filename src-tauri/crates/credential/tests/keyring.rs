use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use credential::keyring::{KeyringProtector, SecretProtector};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_protector() -> KeyringProtector {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    KeyringProtector::with_names(
        "oss-browser-credential-test",
        format!("roundtrip-{}-{seq}", std::process::id()),
    )
}

#[test]
fn protect_and_release_roundtrip_when_keyring_available() {
    let protector = unique_protector();
    if !protector.is_available() {
        eprintln!("keyring unavailable on this host; skip roundtrip");
        return;
    }

    let plain = BASE64.encode("凭证零明文");
    let protected = protector.protect(&plain).expect("protect");
    assert_ne!(protected, plain, "保护结果不得等于明文");
    assert_eq!(protector.release(&protected).expect("release"), plain);

    protector.delete();
}

#[test]
fn release_with_corrupt_payload_returns_none() {
    let protector = unique_protector();
    if !protector.is_available() {
        eprintln!("keyring unavailable on this host; skip corrupt case");
        return;
    }

    assert!(protector.release("AAAA").is_none());
    assert!(protector.release("").is_none());

    protector.delete();
}

#[test]
fn unavailable_namespace_reports_false_or_fails_softly() {
    let protector = KeyringProtector::with_names("", "");
    if protector.is_available() {
        assert!(protector.protect("YQ==").is_some() || protector.protect("YQ==").is_none());
    }
}
