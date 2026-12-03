//! 分片规划纯函数（对齐 node `upload-job-util.prepareChunks/getSensibleChunkSize`）。

use serde::{Deserialize, Serialize};

pub const DEFAULT_PART_SIZE: u64 = 10 * 1024 * 1024;
pub const MAX_PARTS_FOR_SIZE: u64 = 10_000;
pub const DEFAULT_UPLOAD_CONCURRENCY: usize = 5;
pub const DEFAULT_DOWNLOAD_CONCURRENCY: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pub start: u64,
    pub len: u64,
}

/// `max(partSize, ceil(size/10000))`；文件小于 partSize 时直接用整文件大小（单分片）。
pub fn sensible_chunk_size(size: u64, part_size: u64) -> u64 {
    let base = if part_size == 0 {
        DEFAULT_PART_SIZE
    } else {
        part_size
    };
    if size < base {
        return size;
    }
    let ceil = size.div_ceil(MAX_PARTS_FOR_SIZE);
    base.max(ceil)
}

pub fn chunk_count(size: u64, chunk_size: u64) -> usize {
    if size == 0 {
        return 0;
    }
    if chunk_size == 0 || size <= chunk_size {
        return 1;
    }
    size.div_ceil(chunk_size) as usize
}

pub fn plan_chunks(size: u64, chunk_size: u64) -> Vec<Chunk> {
    let count = chunk_count(size, chunk_size);
    let effective = if chunk_size == 0 { size } else { chunk_size };
    let mut chunks = Vec::with_capacity(count);
    for index in 0..count as u64 {
        let start = index * effective;
        let len = if index + 1 == count as u64 {
            size - start
        } else {
            effective
        };
        chunks.push(Chunk { start, len });
    }
    chunks
}
