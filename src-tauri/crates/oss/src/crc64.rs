//! CRC-64/XZ（ECMA-182，refin/refout、初值与终值全 1），与 `x-oss-hash-crc64ecma` 对齐。

use std::sync::OnceLock;

const REFLECTED_POLY: u64 = 0xC96C_5795_D787_0F42;
const INIT: u64 = 0xFFFF_FFFF_FFFF_FFFF;
const XOROUT: u64 = 0xFFFF_FFFF_FFFF_FFFF;

fn table() -> &'static [u64; 256] {
    static TABLE: OnceLock<[u64; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0u64; 256];
        for (index, slot) in table.iter_mut().enumerate() {
            let mut crc = index as u64;
            for _ in 0..8 {
                if crc & 1 == 1 {
                    crc = (crc >> 1) ^ REFLECTED_POLY;
                } else {
                    crc >>= 1;
                }
            }
            *slot = crc;
        }
        table
    })
}

pub fn crc64(bytes: &[u8]) -> u64 {
    let lookup = table();
    let mut crc = INIT;
    for &byte in bytes {
        let index = ((crc ^ byte as u64) & 0xff) as usize;
        crc = lookup[index] ^ (crc >> 8);
    }
    crc ^ XOROUT
}

/// 与 Node `crc64-ecma` 一致的十进制字符串输出（OSS `x-oss-hash-crc64ecma` 格式）。
pub fn crc64_str(bytes: &[u8]) -> String {
    crc64(bytes).to_string()
}
