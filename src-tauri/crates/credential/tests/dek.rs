use std::sync::Arc;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use credential::dek::{
    DekManager, DekSlotStore, MemoryDekSlot, DEGRADE_KEYRING_UNAVAILABLE, DEGRADE_LEGACY_PLAINTEXT,
    DEGRADE_PROTECT_FAILED, DEGRADE_RELEASE_FAILED,
};
use credential::envelope::{DEK_D_PREFIX, DEK_P_PREFIX};
use credential::gcm;
use credential::keyring::SecretProtector;

struct FakeProtector {
    available: bool,
    fail_release: bool,
    key: Vec<u8>,
}

impl FakeProtector {
    fn new(available: bool) -> Self {
        Self {
            available,
            fail_release: false,
            key: vec![9u8; 32],
        }
    }

    fn failing_release() -> Self {
        Self {
            available: true,
            fail_release: true,
            key: vec![9u8; 32],
        }
    }
}

impl SecretProtector for FakeProtector {
    fn is_available(&self) -> bool {
        self.available
    }

    fn protect(&self, plain_b64: &str) -> Option<String> {
        if !self.available {
            return None;
        }
        gcm::gcm_encrypt_b64(&BASE64.encode(&self.key), plain_b64)
    }

    fn release(&self, protected_b64: &str) -> Option<String> {
        if !self.available || self.fail_release {
            return None;
        }
        gcm::gcm_decrypt_b64(&BASE64.encode(&self.key), protected_b64)
    }
}

struct SharedSlot(Arc<MemoryDekSlot>);

impl DekSlotStore for SharedSlot {
    fn read(&self) -> Option<String> {
        self.0.value()
    }

    fn write(&self, value: &str) -> bool {
        DekSlotStore::write(&*self.0, value)
    }
}

fn manager(protector: FakeProtector, slot: Arc<MemoryDekSlot>) -> DekManager {
    DekManager::new(Box::new(protector), Box::new(SharedSlot(slot)))
}

#[test]
fn first_call_creates_protected_slot_and_is_stable() {
    let slot = Arc::new(MemoryDekSlot::new(None));
    let manager = manager(FakeProtector::new(true), slot.clone());

    let dek = manager.dek().expect("dek");
    assert_eq!(dek.len(), 32);
    let stored = slot.value().expect("slot written");
    assert!(stored.starts_with(DEK_P_PREFIX), "stored={stored}");
    assert!(manager.degrade_reason().is_none());

    assert_eq!(manager.dek().unwrap(), dek);
}

#[test]
fn restart_reads_protected_slot() {
    let slot = Arc::new(MemoryDekSlot::new(None));
    let first = manager(FakeProtector::new(true), slot.clone());
    let dek = first.dek().unwrap();
    let stored = slot.value().unwrap();

    let restarted_slot = Arc::new(MemoryDekSlot::new(Some(stored)));
    let second = manager(FakeProtector::new(true), restarted_slot);
    assert_eq!(second.dek().unwrap(), dek);
    assert!(second.degrade_reason().is_none());
}

#[test]
fn legacy_plain_dek_upgrades_to_protected_slot() {
    let dek = vec![5u8; 32];
    let slot = Arc::new(MemoryDekSlot::new(Some(format!(
        "{DEK_D_PREFIX}{}",
        BASE64.encode(&dek)
    ))));
    let manager = manager(FakeProtector::new(true), slot.clone());

    assert_eq!(manager.dek().unwrap(), dek);
    assert!(slot.value().unwrap().starts_with(DEK_P_PREFIX));
    assert!(manager.degrade_reason().is_none());
}

#[test]
fn release_failure_keeps_slot_and_degrades() {
    let original = format!("{DEK_P_PREFIX}broken-payload");
    let slot = Arc::new(MemoryDekSlot::new(Some(original.clone())));
    let manager = manager(FakeProtector::failing_release(), slot.clone());

    let dek = manager.dek().expect("session dek");
    assert_eq!(dek.len(), 32);
    assert_eq!(
        manager.degrade_reason().as_deref(),
        Some(DEGRADE_RELEASE_FAILED)
    );
    assert_eq!(
        slot.value().as_deref(),
        Some(original.as_str()),
        "不得覆盖槽位"
    );
}

#[test]
fn unavailable_keyring_keeps_dek_in_memory_only() {
    let slot = Arc::new(MemoryDekSlot::new(None));
    let manager = manager(FakeProtector::new(false), slot.clone());

    let dek = manager.dek().unwrap();
    assert_eq!(dek.len(), 32);
    assert!(slot.value().is_none(), "不可保护时不得写 dek:d: 明文槽");
    assert_eq!(
        manager.degrade_reason().as_deref(),
        Some(DEGRADE_KEYRING_UNAVAILABLE)
    );
}

#[test]
fn legacy_plain_dek_without_keyring_is_reported() {
    let dek = vec![3u8; 32];
    let slot = Arc::new(MemoryDekSlot::new(Some(format!(
        "{DEK_D_PREFIX}{}",
        BASE64.encode(&dek)
    ))));
    let manager = manager(FakeProtector::new(false), slot.clone());

    assert_eq!(manager.dek().unwrap(), dek);
    assert_eq!(
        manager.degrade_reason().as_deref(),
        Some(DEGRADE_LEGACY_PLAINTEXT)
    );
    assert!(slot.value().unwrap().starts_with(DEK_D_PREFIX));
}

#[test]
fn protect_failure_is_reported_without_slot_write() {
    struct ProtectFail;
    impl SecretProtector for ProtectFail {
        fn is_available(&self) -> bool {
            true
        }
        fn protect(&self, _plain_b64: &str) -> Option<String> {
            None
        }
        fn release(&self, _protected_b64: &str) -> Option<String> {
            None
        }
    }

    let slot = Arc::new(MemoryDekSlot::new(None));
    let manager = DekManager::new(Box::new(ProtectFail), Box::new(SharedSlot(slot.clone())));
    assert_eq!(manager.dek().unwrap().len(), 32);
    assert!(slot.value().is_none());
    assert_eq!(
        manager.degrade_reason().as_deref(),
        Some(DEGRADE_PROTECT_FAILED)
    );
}
