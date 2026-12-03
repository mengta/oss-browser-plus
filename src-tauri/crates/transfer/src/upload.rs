//! 上传执行体：单分片走简单 PUT，多分片走 OSS Multipart，进度回调 + CRC64；支持取消与断点续传。

use std::fs;

use osb_core::AppError;
use oss::client::OssClient;
use oss::crc64::crc64_str;

use crate::checkpoint::UploadCheckpoint;
use crate::chunk::{plan_chunks, sensible_chunk_size, DEFAULT_PART_SIZE};
use crate::control::CancelToken;

#[derive(Debug, Clone)]
pub struct UploadOptions {
    pub bucket: String,
    pub key: String,
    pub file_path: String,
    pub part_size: u64,
    pub content_type: Option<String>,
    pub expected_crc64: Option<String>,
}

impl UploadOptions {
    pub fn new(bucket: &str, key: &str, file_path: &str) -> Self {
        Self {
            bucket: bucket.to_string(),
            key: key.to_string(),
            file_path: file_path.to_string(),
            part_size: DEFAULT_PART_SIZE,
            content_type: None,
            expected_crc64: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct UploadOutcome {
    pub total: u64,
    pub crc64: String,
    pub multipart: bool,
    pub parts: usize,
}

fn read_source(opts: &UploadOptions) -> Result<(Vec<u8>, u64, String), AppError> {
    let data = fs::read(&opts.file_path)
        .map_err(|err| AppError::Io(format!("read {}: {err}", opts.file_path)))?;
    let total = data.len() as u64;
    let crc64 = crc64_str(&data);
    if let Some(expected) = opts.expected_crc64.as_deref() {
        if !expected.is_empty() && expected != crc64 {
            return Err(AppError::Io(format!(
                "crc64 mismatch before upload: expected {expected}, got {crc64}"
            )));
        }
    }
    Ok((data, total, crc64))
}

pub async fn upload_file<F: FnMut(u64, u64)>(
    client: &OssClient,
    opts: &UploadOptions,
    mut on_progress: F,
) -> Result<UploadOutcome, AppError> {
    let (data, total, crc64) = read_source(opts)?;
    on_progress(0, total);
    let chunk_size = sensible_chunk_size(total, opts.part_size);
    let chunks = plan_chunks(total, chunk_size);

    if chunks.len() <= 1 {
        let parts = chunks.len().max(1);
        client
            .put_object_bytes(&opts.bucket, &opts.key, data, opts.content_type.as_deref())
            .await?;
        on_progress(total, total);
        return Ok(UploadOutcome {
            total,
            crc64,
            multipart: false,
            parts,
        });
    }

    let upload_id = client
        .initiate_multipart_upload(&opts.bucket, &opts.key, opts.content_type.as_deref())
        .await?;
    let mut parts: Vec<(u32, String)> = Vec::with_capacity(chunks.len());
    let mut loaded = 0u64;
    for (index, chunk) in chunks.iter().enumerate() {
        let start = chunk.start as usize;
        let end = start + chunk.len as usize;
        let body = data[start..end].to_vec();
        let part_number = (index + 1) as u32;
        let etag = client
            .upload_part(&opts.bucket, &opts.key, &upload_id, part_number, body)
            .await?;
        parts.push((part_number, etag));
        loaded += chunk.len;
        on_progress(loaded, total);
    }
    client
        .complete_multipart_upload(&opts.bucket, &opts.key, &upload_id, &parts)
        .await?;

    Ok(UploadOutcome {
        total,
        crc64,
        multipart: true,
        parts: parts.len(),
    })
}

/// 断点续传版上传：复用 `checkpoint.upload_id`，跳过已传分片；每个分片边界检查取消令牌。
pub async fn upload_file_resume<F: FnMut(u64, u64)>(
    client: &OssClient,
    opts: &UploadOptions,
    checkpoint: &mut UploadCheckpoint,
    cancel: &CancelToken,
    mut on_progress: F,
) -> Result<UploadOutcome, AppError> {
    cancel.check()?;
    let (data, total, crc64) = read_source(opts)?;
    let chunk_size = if checkpoint.chunk_size > 0 {
        checkpoint.chunk_size
    } else {
        sensible_chunk_size(total, opts.part_size)
    };
    let chunks = plan_chunks(total, chunk_size);
    if checkpoint.chunks.is_empty() {
        checkpoint.chunk_size = chunk_size;
        checkpoint.chunks = chunks.clone();
    }

    if chunks.len() <= 1 {
        let parts = chunks.len().max(1);
        client
            .put_object_bytes(&opts.bucket, &opts.key, data, opts.content_type.as_deref())
            .await?;
        on_progress(total, total);
        return Ok(UploadOutcome {
            total,
            crc64,
            multipart: false,
            parts,
        });
    }

    let upload_id = match checkpoint.upload_id.clone() {
        Some(id) => id,
        None => {
            let id = client
                .initiate_multipart_upload(&opts.bucket, &opts.key, opts.content_type.as_deref())
                .await?;
            checkpoint.set_upload_id(&id);
            id
        }
    };

    let mut loaded: u64 = chunks
        .iter()
        .enumerate()
        .filter(|(index, _)| checkpoint.is_part_done((*index + 1) as u32))
        .map(|(_, chunk)| chunk.len)
        .sum();
    on_progress(loaded, total);

    for (index, chunk) in chunks.iter().enumerate() {
        cancel.check()?;
        let part_number = (index + 1) as u32;
        if checkpoint.is_part_done(part_number) {
            continue;
        }
        let start = chunk.start as usize;
        let end = start + chunk.len as usize;
        let body = data[start..end].to_vec();
        let etag = client
            .upload_part(&opts.bucket, &opts.key, &upload_id, part_number, body)
            .await?;
        checkpoint.mark_part(part_number, etag, chunk.len);
        loaded += chunk.len;
        on_progress(loaded, total);
    }

    let mut completed: Vec<(u32, String)> = Vec::with_capacity(chunks.len());
    for part_number in 1..=chunks.len() as u32 {
        let etag = checkpoint
            .part_etag(part_number)
            .ok_or_else(|| AppError::Internal(format!("missing etag for part {part_number}")))?;
        completed.push((part_number, etag));
    }
    cancel.check()?;
    client
        .complete_multipart_upload(&opts.bucket, &opts.key, &upload_id, &completed)
        .await?;

    Ok(UploadOutcome {
        total,
        crc64,
        multipart: true,
        parts: completed.len(),
    })
}
