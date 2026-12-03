use std::collections::BTreeMap;
use std::path::Path;

use crate::coding::{decode_value, normalize_storage_key, read_varint, ScanError, ScanReason};

pub const RECORD_HEADER_SIZE: usize = 7;
pub const TYPE_FULL: u8 = 1;
pub const TYPE_FIRST: u8 = 2;
pub const TYPE_MIDDLE: u8 = 3;
pub const TYPE_LAST: u8 = 4;
pub const KIND_DELETE: u8 = 0;
pub const KIND_VALUE: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalRecord {
    pub key: String,
    pub value: Option<String>,
    pub sequence: u64,
}

pub fn scan_wal(path: &Path) -> Result<Vec<WalRecord>, ScanError> {
    let data = std::fs::read(path)
        .map_err(|error| ScanError::new(ScanReason::NotFound, error.to_string()))?;
    scan_wal_bytes(&data)
}

pub fn scan_wal_bytes(data: &[u8]) -> Result<Vec<WalRecord>, ScanError> {
    let mut logicals: Vec<Vec<u8>> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut pos = 0usize;

    while pos + RECORD_HEADER_SIZE <= data.len() {
        let length = u16::from_le_bytes([data[pos + 4], data[pos + 5]]) as usize;
        let kind = data[pos + 6];
        let start = pos + RECORD_HEADER_SIZE;
        if start + length > data.len() {
            break;
        }
        let payload = &data[start..start + length];
        match kind {
            TYPE_FULL => logicals.push(payload.to_vec()),
            TYPE_FIRST => {
                current.clear();
                current.extend_from_slice(payload);
            }
            TYPE_MIDDLE => {
                if current.is_empty() {
                    return Err(ScanError::new(
                        ScanReason::Unparsed,
                        "middle record without first",
                    ));
                }
                current.extend_from_slice(payload);
            }
            TYPE_LAST => {
                if current.is_empty() {
                    return Err(ScanError::new(
                        ScanReason::Unparsed,
                        "last record without first",
                    ));
                }
                current.extend_from_slice(payload);
                logicals.push(std::mem::take(&mut current));
            }
            other => {
                return Err(ScanError::new(
                    ScanReason::Unparsed,
                    format!("bad record type {other}"),
                ))
            }
        }
        pos = start + length;
    }

    let mut records = Vec::new();
    for logical in logicals {
        records.extend(parse_write_batch(&logical)?);
    }
    Ok(records)
}

fn parse_write_batch(buf: &[u8]) -> Result<Vec<WalRecord>, ScanError> {
    if buf.len() < 12 {
        return Err(ScanError::new(ScanReason::Unparsed, "batch too short"));
    }
    let start_sequence = u64::from_le_bytes(buf[0..8].try_into().unwrap());
    let count = u32::from_le_bytes(buf[8..12].try_into().unwrap());
    let mut pos = 12usize;
    let mut out = Vec::new();

    for offset in 0..count {
        if pos >= buf.len() {
            return Err(ScanError::new(
                ScanReason::Unparsed,
                "batch item out of range",
            ));
        }
        let kind = buf[pos];
        pos += 1;
        let key_len = varint(buf, &mut pos)? as usize;
        if pos + key_len > buf.len() {
            return Err(ScanError::new(
                ScanReason::Unparsed,
                "batch key out of range",
            ));
        }
        let key_raw = &buf[pos..pos + key_len];
        pos += key_len;

        let value = match kind {
            KIND_VALUE => {
                let value_len = varint(buf, &mut pos)? as usize;
                if pos + value_len > buf.len() {
                    return Err(ScanError::new(
                        ScanReason::Unparsed,
                        "batch value out of range",
                    ));
                }
                let value = decode_value(&buf[pos..pos + value_len]);
                pos += value_len;
                value
            }
            KIND_DELETE => None,
            other => {
                return Err(ScanError::new(
                    ScanReason::Unparsed,
                    format!("bad batch kind {other}"),
                ))
            }
        };

        if let Some(key) = normalize_storage_key(key_raw) {
            out.push(WalRecord {
                key,
                value,
                sequence: start_sequence + u64::from(offset),
            });
        }
    }
    Ok(out)
}

/// 同键多版本取最新 sequence；删除记录保留为 `None` 并参与覆盖。
pub fn merge_records(records: Vec<WalRecord>) -> Vec<WalRecord> {
    let mut merged: BTreeMap<String, WalRecord> = BTreeMap::new();
    for record in records {
        match merged.get(&record.key) {
            Some(existing) if existing.sequence > record.sequence => {}
            _ => {
                merged.insert(record.key.clone(), record);
            }
        }
    }
    merged.into_values().collect()
}

fn varint(buf: &[u8], pos: &mut usize) -> Result<u64, ScanError> {
    read_varint(buf, pos).ok_or_else(|| ScanError::new(ScanReason::Unparsed, "bad varint"))
}
