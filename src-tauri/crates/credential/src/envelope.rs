use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

use crate::gcm;
use crate::legacy::{legacy_cipher, legacy_decipher, LEGACY_DEFAULT_KEY};

pub const V2_PREFIX: &str = "enc:v2:";
pub const V2D_PREFIX: &str = "enc:v2d:";
pub const DEK_P_PREFIX: &str = "dek:p:";
pub const DEK_D_PREFIX: &str = "dek:d:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Empty,
    V2,
    V2d,
    V1,
    V0,
    Corrupt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub format: Format,
    pub plain: Option<String>,
    pub needs_upgrade: bool,
}

impl Decoded {
    fn corrupt() -> Self {
        Self {
            format: Format::Corrupt,
            plain: None,
            needs_upgrade: false,
        }
    }
}

fn is_legacy_hex(raw: &str) -> bool {
    raw.len() >= 32 && raw.len() % 2 == 0 && raw.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn decode(
    raw: &str,
    dek: Option<&[u8]>,
    legacy_plain: bool,
    keyring_available: bool,
) -> Decoded {
    if raw.is_empty() {
        return Decoded {
            format: Format::Empty,
            plain: None,
            needs_upgrade: false,
        };
    }

    if let Some(payload) = raw.strip_prefix(V2_PREFIX) {
        return match dek.and_then(|dek| decrypt_gcm(dek, payload)) {
            Some(plain) => Decoded {
                format: Format::V2,
                plain: Some(plain),
                needs_upgrade: false,
            },
            None => Decoded::corrupt(),
        };
    }

    if let Some(payload) = raw.strip_prefix(V2D_PREFIX) {
        return match dek.and_then(|dek| decrypt_gcm(dek, payload)) {
            Some(plain) => Decoded {
                format: Format::V2d,
                plain: Some(plain),
                needs_upgrade: keyring_available,
            },
            None => Decoded::corrupt(),
        };
    }

    if is_legacy_hex(raw) {
        if let Some(plain) = legacy_decipher(raw, LEGACY_DEFAULT_KEY, None) {
            return Decoded {
                format: Format::V1,
                plain: Some(plain),
                needs_upgrade: true,
            };
        }
        return Decoded::corrupt();
    }

    if legacy_plain {
        return Decoded {
            format: Format::V0,
            plain: Some(raw.to_string()),
            needs_upgrade: true,
        };
    }

    Decoded::corrupt()
}

fn decrypt_gcm(dek: &[u8], payload: &str) -> Option<String> {
    let plain_b64 = gcm::gcm_decrypt_b64(&BASE64.encode(dek), payload)?;
    let plain = BASE64.decode(plain_b64).ok()?;
    String::from_utf8(plain).ok()
}

/// 按 `keyring_available` 选择 `enc:v2:` / `enc:v2d:` 前缀。
pub fn encode(plain: &str, dek: &[u8], keyring_available: bool) -> Option<String> {
    if dek.len() != gcm::GCM_KEY_LEN {
        return None;
    }
    let plain_b64 = BASE64.encode(plain.as_bytes());
    let cipher = gcm::gcm_encrypt_b64(&BASE64.encode(dek), &plain_b64)?;
    let prefix = if keyring_available {
        V2_PREFIX
    } else {
        V2D_PREFIX
    };
    Some(format!("{prefix}{cipher}"))
}

/// 旧版默认算法加密（v1），供迁移与回退工具使用。
pub fn encode_legacy(plain: &str) -> Option<String> {
    legacy_cipher(plain, LEGACY_DEFAULT_KEY, None)
}
