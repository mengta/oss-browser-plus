use std::collections::BTreeMap;
use std::path::Path;

use crate::block::{decode_block, BlockEntry, BLOCK_TRAILER_SIZE};
use crate::coding::{decode_value, normalize_storage_key, read_varint, ScanError, ScanReason};

pub const FOOTER_SIZE: usize = 48;
pub const MAGIC: [u8; 8] = [0x57, 0xfb, 0x80, 0x8b, 0x24, 0x75, 0x47, 0xdb];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub key: String,
    pub value: Option<String>,
}

pub fn scan_sstable(path: &Path) -> Result<Vec<Record>, ScanError> {
    let data = std::fs::read(path)
        .map_err(|error| ScanError::new(ScanReason::NotFound, error.to_string()))?;
    scan_sstable_bytes(&data)
}

pub fn scan_sstable_bytes(data: &[u8]) -> Result<Vec<Record>, ScanError> {
    if data.len() < FOOTER_SIZE {
        return Err(ScanError::new(
            ScanReason::Unparsed,
            "file shorter than footer",
        ));
    }
    let footer = &data[data.len() - FOOTER_SIZE..];
    if footer[40..48] != MAGIC {
        return Err(ScanError::new(ScanReason::Unparsed, "bad footer magic"));
    }

    let mut pos = 0usize;
    let (_, _meta_size) = decode_handle(footer, &mut pos)?;
    let (index_offset, index_size) = decode_handle(footer, &mut pos)?;
    let index_entries = read_block(data, index_offset, index_size)?;

    let mut merged: BTreeMap<String, Option<String>> = BTreeMap::new();
    for entry in index_entries {
        let mut value_pos = 0usize;
        let block_offset = varint(&entry.value, &mut value_pos)? as usize;
        let block_size = varint(&entry.value, &mut value_pos)? as usize;
        for kv in read_block(data, block_offset, block_size)? {
            let user_key = if kv.key.len() > 8 {
                &kv.key[..kv.key.len() - 8]
            } else {
                kv.key.as_slice()
            };
            if let Some(key) = normalize_storage_key(user_key) {
                merged.insert(key, decode_value(&kv.value));
            }
        }
    }

    Ok(merged
        .into_iter()
        .map(|(key, value)| Record { key, value })
        .collect())
}

fn decode_handle(buf: &[u8], pos: &mut usize) -> Result<(usize, usize), ScanError> {
    let offset = varint(buf, pos)? as usize;
    let size = varint(buf, pos)? as usize;
    Ok((offset, size))
}

fn read_block(data: &[u8], offset: usize, size: usize) -> Result<Vec<BlockEntry>, ScanError> {
    let end = offset
        .checked_add(size)
        .ok_or_else(|| ScanError::new(ScanReason::Unparsed, "block offset overflow"))?;
    if end + BLOCK_TRAILER_SIZE > data.len() {
        return Err(ScanError::new(ScanReason::Unparsed, "block out of range"));
    }
    let compression = data[end];
    decode_block(&data[offset..end], compression)
}

fn varint(buf: &[u8], pos: &mut usize) -> Result<u64, ScanError> {
    read_varint(buf, pos).ok_or_else(|| ScanError::new(ScanReason::Unparsed, "bad varint"))
}
