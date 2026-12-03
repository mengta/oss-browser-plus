use std::fmt;

use osb_core::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanReason {
    NotFound,
    Unparsed,
    SnappyUnsupported,
}

impl ScanReason {
    pub fn code(&self) -> &'static str {
        match self {
            ScanReason::NotFound => "leveldb_not_found",
            ScanReason::Unparsed => "leveldb_unparsed",
            ScanReason::SnappyUnsupported => "snappy_unsupported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanError {
    pub reason: ScanReason,
    pub detail: String,
}

impl ScanError {
    pub fn new(reason: ScanReason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.reason.code()
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.detail)
    }
}

impl std::error::Error for ScanError {}

impl From<ScanError> for AppError {
    fn from(error: ScanError) -> Self {
        AppError::Internal(error.to_string())
    }
}

pub fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let byte = buf[*pos];
        *pos += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
    }
    None
}

/// 值首字节 `0x00` = UTF-16LE，`0x01` = UTF-8，其他按 UTF-8 原样。
pub fn decode_value(bytes: &[u8]) -> Option<String> {
    match bytes.first().copied() {
        Some(0) => decode_utf16(&bytes[1..]),
        Some(1) => String::from_utf8(bytes[1..].to_vec()).ok(),
        Some(_) => String::from_utf8(bytes.to_vec()).ok(),
        None => Some(String::new()),
    }
}

fn decode_utf16(bytes: &[u8]) -> Option<String> {
    if bytes.len() % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// `_<origin>\x00<key>`（可带 `\x01` 类型前缀）→ 业务键名。
pub fn normalize_storage_key(raw: &[u8]) -> Option<String> {
    let text = String::from_utf8(raw.to_vec()).ok()?;
    let stripped = text.strip_prefix('_')?;
    let (_, key) = stripped.split_once('\0')?;
    let key = key.strip_prefix('\u{1}').unwrap_or(key);
    if key.is_empty() {
        None
    } else {
        Some(key.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for value in [0u64, 1, 127, 128, 300, 16384] {
            let mut encoded = Vec::new();
            let mut rest = value;
            loop {
                let mut byte = (rest & 0x7f) as u8;
                rest >>= 7;
                if rest != 0 {
                    byte |= 0x80;
                }
                encoded.push(byte);
                if rest == 0 {
                    break;
                }
            }
            let mut pos = 0;
            assert_eq!(read_varint(&encoded, &mut pos), Some(value));
            assert_eq!(pos, encoded.len());
        }
    }

    #[test]
    fn decodes_utf16_and_utf8_values() {
        let mut utf16 = vec![0];
        utf16.extend_from_slice(&[0x2d, 0x4e, 0x87, 0x65]);
        assert_eq!(decode_value(&utf16).as_deref(), Some("中文"));

        let mut utf8 = vec![1];
        utf8.extend_from_slice("plain".as_bytes());
        assert_eq!(decode_value(&utf8).as_deref(), Some("plain"));

        assert_eq!(decode_value(b"raw").as_deref(), Some("raw"));
        assert_eq!(decode_value(&[]).as_deref(), Some(""));
    }

    #[test]
    fn normalizes_storage_keys() {
        assert_eq!(
            normalize_storage_key(b"_file://\x00\x01auth-info").as_deref(),
            Some("auth-info")
        );
        assert_eq!(
            normalize_storage_key(b"_file://\x00auth-keep").as_deref(),
            Some("auth-keep")
        );
        assert!(normalize_storage_key(b"META:file://").is_none());
        assert!(normalize_storage_key(b"_file://auth").is_none());
    }
}
