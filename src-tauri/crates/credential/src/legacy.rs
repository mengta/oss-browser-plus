use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use md5::{Digest, Md5};

pub const LEGACY_DEFAULT_KEY: &[u8] = b"x82m#*lx8vv";
pub const LEGACY_DEFAULT_ALGORITHM: &str = "aes192";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AlgoSpec {
    key_len: usize,
    iv_len: usize,
}

fn resolve(algorithm: Option<&str>) -> Option<AlgoSpec> {
    match algorithm.unwrap_or(LEGACY_DEFAULT_ALGORITHM) {
        "aes128" | "aes-128-cbc" => Some(AlgoSpec {
            key_len: 16,
            iv_len: 16,
        }),
        "aes192" | "aes-192-cbc" => Some(AlgoSpec {
            key_len: 24,
            iv_len: 16,
        }),
        "aes256" | "aes-256-cbc" => Some(AlgoSpec {
            key_len: 32,
            iv_len: 16,
        }),
        _ => None,
    }
}

fn derive_key_iv(password: &[u8], key_len: usize, iv_len: usize) -> (Vec<u8>, Vec<u8>) {
    let total = key_len + iv_len;
    let mut material = Vec::with_capacity(total + 16);
    let mut previous: Vec<u8> = Vec::new();
    while material.len() < total {
        let mut hasher = Md5::new();
        hasher.update(&previous);
        hasher.update(password);
        previous = hasher.finalize().to_vec();
        material.extend_from_slice(&previous);
    }
    (
        material[..key_len].to_vec(),
        material[key_len..total].to_vec(),
    )
}

fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

pub fn legacy_cipher(plain: &str, key: &[u8], algorithm: Option<&str>) -> Option<String> {
    let spec = resolve(algorithm)?;
    let (key, iv) = derive_key_iv(key, spec.key_len, spec.iv_len);
    let data = plain.as_bytes();
    let cipher = match spec.key_len {
        16 => cbc::Encryptor::<aes::Aes128>::new_from_slices(&key, &iv)
            .ok()?
            .encrypt_padded_vec_mut::<Pkcs7>(data),
        24 => cbc::Encryptor::<aes::Aes192>::new_from_slices(&key, &iv)
            .ok()?
            .encrypt_padded_vec_mut::<Pkcs7>(data),
        _ => cbc::Encryptor::<aes::Aes256>::new_from_slices(&key, &iv)
            .ok()?
            .encrypt_padded_vec_mut::<Pkcs7>(data),
    };
    Some(hex_encode(&cipher))
}

pub fn legacy_decipher(cipher_hex: &str, key: &[u8], algorithm: Option<&str>) -> Option<String> {
    let spec = resolve(algorithm)?;
    let data = hex_decode(cipher_hex)?;
    let (key, iv) = derive_key_iv(key, spec.key_len, spec.iv_len);
    let plain = match spec.key_len {
        16 => cbc::Decryptor::<aes::Aes128>::new_from_slices(&key, &iv)
            .ok()?
            .decrypt_padded_vec_mut::<Pkcs7>(&data)
            .ok()?,
        24 => cbc::Decryptor::<aes::Aes192>::new_from_slices(&key, &iv)
            .ok()?
            .decrypt_padded_vec_mut::<Pkcs7>(&data)
            .ok()?,
        _ => cbc::Decryptor::<aes::Aes256>::new_from_slices(&key, &iv)
            .ok()?
            .decrypt_padded_vec_mut::<Pkcs7>(&data)
            .ok()?,
    };
    String::from_utf8(plain).ok()
}
