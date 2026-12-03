use crate::coding::{read_varint, ScanError, ScanReason};

pub const NO_COMPRESSION: u8 = 0;
pub const SNAPPY_COMPRESSION: u8 = 1;
pub const BLOCK_TRAILER_SIZE: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntry {
    pub key: Vec<u8>,
    pub value: Vec<u8>,
}

pub fn decode_block(content: &[u8], compression: u8) -> Result<Vec<BlockEntry>, ScanError> {
    let body = match compression {
        NO_COMPRESSION => content.to_vec(),
        SNAPPY_COMPRESSION => snap::raw::Decoder::new()
            .decompress_vec(content)
            .map_err(|error| ScanError::new(ScanReason::Unparsed, error.to_string()))?,
        other => {
            return Err(ScanError::new(
                ScanReason::SnappyUnsupported,
                format!("unsupported compression {other}"),
            ))
        }
    };
    parse_entries(&body)
}

pub fn parse_entries(body: &[u8]) -> Result<Vec<BlockEntry>, ScanError> {
    if body.len() < 4 {
        return Err(ScanError::new(ScanReason::Unparsed, "block too short"));
    }
    let restart_count = u32::from_le_bytes(body[body.len() - 4..].try_into().unwrap()) as usize;
    let restart_bytes = restart_count
        .checked_mul(4)
        .ok_or_else(|| ScanError::new(ScanReason::Unparsed, "restart overflow"))?;
    if body.len() < 4 + restart_bytes {
        return Err(ScanError::new(ScanReason::Unparsed, "restart out of range"));
    }
    let entries_end = body.len() - 4 - restart_bytes;

    let mut entries = Vec::new();
    let mut last_key = Vec::new();
    let mut pos = 0usize;
    while pos < entries_end {
        let shared = varint(body, &mut pos)? as usize;
        let non_shared = varint(body, &mut pos)? as usize;
        let value_len = varint(body, &mut pos)? as usize;
        if shared > last_key.len() {
            return Err(ScanError::new(
                ScanReason::Unparsed,
                "shared prefix overflow",
            ));
        }
        if pos + non_shared + value_len > entries_end {
            return Err(ScanError::new(ScanReason::Unparsed, "entry out of range"));
        }
        let mut key = last_key[..shared].to_vec();
        key.extend_from_slice(&body[pos..pos + non_shared]);
        pos += non_shared;
        let value = body[pos..pos + value_len].to_vec();
        pos += value_len;
        last_key = key.clone();
        entries.push(BlockEntry { key, value });
    }
    Ok(entries)
}

fn varint(buf: &[u8], pos: &mut usize) -> Result<u64, ScanError> {
    read_varint(buf, pos).ok_or_else(|| ScanError::new(ScanReason::Unparsed, "bad varint"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_entries(entries: &[(&[u8], &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut previous: Vec<u8> = Vec::new();
        for (key, value) in entries {
            let shared = previous
                .iter()
                .zip(key.iter())
                .take_while(|(a, b)| a == b)
                .count();
            out.push(shared as u8);
            out.push((key.len() - shared) as u8);
            out.push(value.len() as u8);
            out.extend_from_slice(&key[shared..]);
            out.extend_from_slice(value);
            previous = key.to_vec();
        }
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out
    }

    #[test]
    fn parses_prefix_compressed_entries() {
        let body = encode_entries(&[(b"abc", b"1"), (b"abd", b"2"), (b"zzz", b"3")]);
        let entries = parse_entries(&body).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].key, b"abc");
        assert_eq!(entries[1].key, b"abd");
        assert_eq!(entries[2].value, b"3");
    }

    #[test]
    fn rejects_truncated_block() {
        assert!(parse_entries(&[1, 2]).is_err());
    }
}
