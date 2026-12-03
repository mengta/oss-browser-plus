use std::sync::Mutex;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

use crate::envelope::{DEK_D_PREFIX, DEK_P_PREFIX};
use crate::gcm::GCM_KEY_LEN;
use crate::keyring::SecretProtector;

pub const DEGRADE_RELEASE_FAILED: &str = "release-failed";
pub const DEGRADE_PROTECT_FAILED: &str = "protect-failed";
pub const DEGRADE_KEYRING_UNAVAILABLE: &str = "safe-storage-unavailable";
pub const DEGRADE_LEGACY_PLAINTEXT: &str = "legacy-plaintext";

pub trait DekSlotStore: Send + Sync {
    fn read(&self) -> Option<String>;
    fn write(&self, value: &str) -> bool;
}

#[derive(Debug, Default)]
pub struct MemoryDekSlot {
    value: Mutex<Option<String>>,
}

impl MemoryDekSlot {
    pub fn new(initial: Option<String>) -> Self {
        Self {
            value: Mutex::new(initial),
        }
    }

    pub fn value(&self) -> Option<String> {
        self.value
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl DekSlotStore for MemoryDekSlot {
    fn read(&self) -> Option<String> {
        self.value()
    }

    fn write(&self, value: &str) -> bool {
        *self
            .value
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(value.to_string());
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DekState {
    pub available: bool,
    pub protected: bool,
    pub degrade_reason: Option<String>,
}

pub struct DekManager {
    protector: Box<dyn SecretProtector>,
    slot: Box<dyn DekSlotStore>,
    cached: Mutex<Option<Vec<u8>>>,
    degrade_reason: Mutex<Option<String>>,
}

impl DekManager {
    pub fn new(protector: Box<dyn SecretProtector>, slot: Box<dyn DekSlotStore>) -> Self {
        Self {
            protector,
            slot,
            cached: Mutex::new(None),
            degrade_reason: Mutex::new(None),
        }
    }

    pub fn dek(&self) -> Option<Vec<u8>> {
        if let Some(cached) = self
            .cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
        {
            return Some(cached);
        }

        let available = self.protector.is_available();
        let slot = self.slot.read();
        let dek = match slot.as_deref() {
            Some(value) if value.starts_with(DEK_P_PREFIX) => {
                let payload = &value[DEK_P_PREFIX.len()..];
                match self
                    .protector
                    .release(payload)
                    .and_then(|released| BASE64.decode(released).ok())
                    .filter(|key| key.len() == GCM_KEY_LEN)
                {
                    Some(key) => key,
                    None => {
                        self.mark_degrade(DEGRADE_RELEASE_FAILED);
                        random_dek()?
                    }
                }
            }
            Some(value) if value.starts_with(DEK_D_PREFIX) => {
                let key = BASE64.decode(&value[DEK_D_PREFIX.len()..]).ok()?;
                if available {
                    if let Some(protected) = self.protector.protect(&BASE64.encode(&key)) {
                        if !self.slot.write(&format!("{DEK_P_PREFIX}{protected}")) {
                            self.mark_degrade(DEGRADE_PROTECT_FAILED);
                        }
                    } else {
                        self.mark_degrade(DEGRADE_PROTECT_FAILED);
                    }
                } else {
                    self.mark_degrade(DEGRADE_LEGACY_PLAINTEXT);
                }
                key
            }
            _ => {
                let key = random_dek()?;
                if available {
                    match self.protector.protect(&BASE64.encode(&key)) {
                        Some(protected) => {
                            if !self.slot.write(&format!("{DEK_P_PREFIX}{protected}")) {
                                self.mark_degrade(DEGRADE_PROTECT_FAILED);
                            }
                        }
                        None => self.mark_degrade(DEGRADE_PROTECT_FAILED),
                    }
                } else {
                    self.mark_degrade(DEGRADE_KEYRING_UNAVAILABLE);
                }
                key
            }
        };

        *self
            .cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(dek.clone());
        Some(dek)
    }

    pub fn state(&self) -> DekState {
        let slot = self.slot.read();
        let protected = slot
            .as_deref()
            .map(|value| value.starts_with(DEK_P_PREFIX))
            .unwrap_or(false);
        DekState {
            available: self.keyring_available(),
            protected,
            degrade_reason: self.degrade_reason(),
        }
    }

    pub fn degrade_reason(&self) -> Option<String> {
        self.degrade_reason
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn keyring_available(&self) -> bool {
        self.protector.is_available()
    }

    pub fn cached(&self) -> Option<Vec<u8>> {
        self.cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn mark_degrade(&self, reason: &str) {
        let mut degrade = self
            .degrade_reason
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if degrade.is_none() {
            *degrade = Some(reason.to_string());
        }
    }
}

fn random_dek() -> Option<Vec<u8>> {
    let mut key = [0u8; GCM_KEY_LEN];
    getrandom::getrandom(&mut key).ok()?;
    Some(key.to_vec())
}
