use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

pub const GCM_IV_LEN: usize = 12;
pub const GCM_TAG_LEN: usize = 16;
pub const GCM_KEY_LEN: usize = 32;

pub fn gcm_encrypt_with_iv(key: &[u8], iv: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    if key.len() != GCM_KEY_LEN || iv.len() != GCM_IV_LEN {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let sealed = cipher
        .encrypt(
            Nonce::from_slice(iv),
            Payload {
                msg: plain,
                aad: b"",
            },
        )
        .ok()?;
    if sealed.len() < GCM_TAG_LEN {
        return None;
    }
    let split = sealed.len() - GCM_TAG_LEN;
    let mut out = Vec::with_capacity(iv.len() + sealed.len());
    out.extend_from_slice(iv);
    out.extend_from_slice(&sealed[split..]);
    out.extend_from_slice(&sealed[..split]);
    Some(out)
}

pub fn gcm_encrypt(key: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    let mut iv = [0u8; GCM_IV_LEN];
    getrandom::getrandom(&mut iv).ok()?;
    gcm_encrypt_with_iv(key, &iv, plain)
}

pub fn gcm_decrypt(key: &[u8], payload: &[u8]) -> Option<Vec<u8>> {
    if key.len() != GCM_KEY_LEN || payload.len() < GCM_IV_LEN + GCM_TAG_LEN {
        return None;
    }
    let iv = &payload[..GCM_IV_LEN];
    let tag = &payload[GCM_IV_LEN..GCM_IV_LEN + GCM_TAG_LEN];
    let body = &payload[GCM_IV_LEN + GCM_TAG_LEN..];

    let mut sealed = Vec::with_capacity(body.len() + GCM_TAG_LEN);
    sealed.extend_from_slice(body);
    sealed.extend_from_slice(tag);
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    cipher
        .decrypt(
            Nonce::from_slice(iv),
            Payload {
                msg: &sealed,
                aad: b"",
            },
        )
        .ok()
}

pub fn gcm_encrypt_b64(key_b64: &str, plain_b64: &str) -> Option<String> {
    let key = BASE64.decode(key_b64).ok()?;
    let plain = BASE64.decode(plain_b64).ok()?;
    Some(BASE64.encode(gcm_encrypt(&key, &plain)?))
}

pub fn gcm_decrypt_b64(key_b64: &str, cipher_b64: &str) -> Option<String> {
    let key = BASE64.decode(key_b64).ok()?;
    let payload = BASE64.decode(cipher_b64).ok()?;
    Some(BASE64.encode(gcm_decrypt(&key, &payload)?))
}
