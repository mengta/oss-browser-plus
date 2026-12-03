use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

use crate::gcm;

pub const SERVICE: &str = "oss-browser-plus";
pub const LEGACY_SERVICE: &str = "oss-browser";
pub const MASTER_ACCOUNT: &str = "credential-master-key";
pub const MASTER_KEY_LEN: usize = 32;

pub trait SecretProtector: Send + Sync {
    fn is_available(&self) -> bool;
    fn protect(&self, plain_b64: &str) -> Option<String>;
    fn release(&self, protected_b64: &str) -> Option<String>;
}

#[derive(Debug, Clone)]
pub struct KeyringProtector {
    service: String,
    account: String,
    legacy_service: Option<String>,
    cached: Arc<Mutex<Option<Vec<u8>>>>,
}

impl Default for KeyringProtector {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyringProtector {
    pub fn new() -> Self {
        Self {
            service: SERVICE.to_string(),
            account: MASTER_ACCOUNT.to_string(),
            legacy_service: Some(LEGACY_SERVICE.to_string()),
            cached: Arc::new(Mutex::new(None)),
        }
    }

    pub fn with_names(service: impl Into<String>, account: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            account: account.into(),
            legacy_service: None,
            cached: Arc::new(Mutex::new(None)),
        }
    }

    fn entry(&self) -> Option<keyring::Entry> {
        keyring::Entry::new(&self.service, &self.account).ok()
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, Option<Vec<u8>>> {
        self.cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn master_key(&self) -> Option<Vec<u8>> {
        if let Some(cached) = self.cache().clone() {
            return Some(cached);
        }

        let entry = self.entry()?;
        let key = match entry.get_password() {
            Ok(value) => decode_master_key(&value),
            Err(keyring::Error::NoEntry) => self.adopt_or_create(&entry),
            Err(_) => None,
        }?;

        *self.cache() = Some(key.clone());
        Some(key)
    }

    fn adopt_or_create(&self, entry: &keyring::Entry) -> Option<Vec<u8>> {
        if let Some(service) = &self.legacy_service {
            if let Ok(legacy) = keyring::Entry::new(service, &self.account) {
                if let Ok(value) = legacy.get_password() {
                    if let Some(key) = decode_master_key(&value) {
                        entry.set_password(&BASE64.encode(&key)).ok()?;
                        return Some(key);
                    }
                }
            }
        }

        let mut key = [0u8; MASTER_KEY_LEN];
        getrandom::getrandom(&mut key).ok()?;
        entry.set_password(&BASE64.encode(key)).ok()?;
        Some(key.to_vec())
    }

    /// 删除本保护器使用的系统凭据槽位（测试与卸载清理用）。
    pub fn delete(&self) -> bool {
        *self.cache() = None;
        self.entry()
            .map(|entry| entry.delete_credential().is_ok())
            .unwrap_or(false)
    }
}

fn decode_master_key(value: &str) -> Option<Vec<u8>> {
    let key = BASE64.decode(value).ok()?;
    if key.len() == MASTER_KEY_LEN {
        Some(key)
    } else {
        None
    }
}

impl SecretProtector for KeyringProtector {
    fn is_available(&self) -> bool {
        let Some(entry) = self.entry() else {
            return false;
        };
        match entry.get_password() {
            Ok(_) | Err(keyring::Error::NoEntry) => true,
            Err(_) => false,
        }
    }

    fn protect(&self, plain_b64: &str) -> Option<String> {
        let key = self.master_key()?;
        gcm::gcm_encrypt_b64(&BASE64.encode(&key), plain_b64)
    }

    fn release(&self, protected_b64: &str) -> Option<String> {
        let key = self.master_key()?;
        gcm::gcm_decrypt_b64(&BASE64.encode(&key), protected_b64)
    }
}
