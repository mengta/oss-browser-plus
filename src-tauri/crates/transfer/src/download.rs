//! 下载执行体：HEAD 取长度 → Range 分段下载写盘（磁盘不足/写失败转 IO，已写分片保留）；支持取消与断点续传。

use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use osb_core::AppError;
use oss::client::OssClient;
use oss::crc64::crc64_str;

use crate::checkpoint::DownloadCheckpoint;
use crate::chunk::{plan_chunks, sensible_chunk_size, DEFAULT_PART_SIZE};
use crate::control::CancelToken;

#[derive(Debug, Clone)]
pub struct DownloadOptions {
    pub bucket: String,
    pub key: String,
    pub save_path: String,
    pub part_size: u64,
    pub expected_crc64: Option<String>,
}

impl DownloadOptions {
    pub fn new(bucket: &str, key: &str, save_path: &str) -> Self {
        Self {
            bucket: bucket.to_string(),
            key: key.to_string(),
            save_path: save_path.to_string(),
            part_size: DEFAULT_PART_SIZE,
            expected_crc64: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadOutcome {
    pub total: u64,
    pub crc64: String,
    pub parts: usize,
}

fn ensure_parent(save_path: &str) -> Result<(), AppError> {
    if let Some(parent) = Path::new(save_path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|err| AppError::Io(format!("create dir {}: {err}", parent.display())))?;
        }
    }
    Ok(())
}

fn verify_crc(save_path: &str, expected: Option<&str>) -> Result<String, AppError> {
    match expected {
        Some(expected) if !expected.is_empty() => {
            let bytes = fs::read(save_path)
                .map_err(|err| AppError::Io(format!("reread {save_path}: {err}")))?;
            let computed = crc64_str(&bytes);
            if computed != expected {
                return Err(AppError::Io(format!(
                    "crc64 mismatch after download: expected {expected}, got {computed}"
                )));
            }
            Ok(computed)
        }
        _ => Ok(String::new()),
    }
}

pub async fn download_file<F: FnMut(u64, u64)>(
    client: &OssClient,
    opts: &DownloadOptions,
    mut on_progress: F,
) -> Result<DownloadOutcome, AppError> {
    let length = client.object_length(&opts.bucket, &opts.key).await?;
    ensure_parent(&opts.save_path)?;

    let mut file = fs::File::create(&opts.save_path)
        .map_err(|err| AppError::Io(format!("create {}: {err}", opts.save_path)))?;
    on_progress(0, length);

    let chunk_size = sensible_chunk_size(length, opts.part_size);
    let chunks = plan_chunks(length, chunk_size);
    let mut loaded = 0u64;
    for chunk in &chunks {
        if chunk.len == 0 {
            continue;
        }
        let end = chunk.start + chunk.len - 1;
        let body = client
            .get_object_range(&opts.bucket, &opts.key, chunk.start, end)
            .await?;
        file.seek(SeekFrom::Start(chunk.start))
            .map_err(|err| AppError::Io(format!("seek: {err}")))?;
        file.write_all(&body)
            .map_err(|err| AppError::Io(format!("write {}: {err}", opts.save_path)))?;
        loaded += body.len() as u64;
        on_progress(loaded.min(length), length);
    }
    file.flush()
        .map_err(|err| AppError::Io(format!("flush: {err}")))?;
    drop(file);

    let crc64 = verify_crc(&opts.save_path, opts.expected_crc64.as_deref())?;
    Ok(DownloadOutcome {
        total: length,
        crc64,
        parts: chunks.len(),
    })
}

/// 断点续传版下载：跳过 `checkpoint` 中已完成区间，其余追加写入已有文件（不截断）；分片边界检查取消。
pub async fn download_file_resume<F: FnMut(u64, u64)>(
    client: &OssClient,
    opts: &DownloadOptions,
    checkpoint: &mut DownloadCheckpoint,
    cancel: &CancelToken,
    mut on_progress: F,
) -> Result<DownloadOutcome, AppError> {
    cancel.check()?;
    let length = client.object_length(&opts.bucket, &opts.key).await?;
    ensure_parent(&opts.save_path)?;

    let chunk_size = if checkpoint.chunk_size > 0 {
        checkpoint.chunk_size
    } else {
        sensible_chunk_size(length, opts.part_size)
    };
    let chunks = plan_chunks(length, chunk_size);
    if checkpoint.chunks.is_empty() {
        checkpoint.chunk_size = chunk_size;
        checkpoint.chunks = chunks.clone();
    }

    let mut file = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&opts.save_path)
        .map_err(|err| AppError::Io(format!("open {}: {err}", opts.save_path)))?;

    let mut loaded: u64 = chunks
        .iter()
        .filter(|chunk| checkpoint.is_done(chunk.start))
        .map(|chunk| chunk.len)
        .sum();
    on_progress(loaded, length);

    for chunk in &chunks {
        cancel.check()?;
        if chunk.len == 0 || checkpoint.is_done(chunk.start) {
            continue;
        }
        let end = chunk.start + chunk.len - 1;
        let body = client
            .get_object_range(&opts.bucket, &opts.key, chunk.start, end)
            .await?;
        file.seek(SeekFrom::Start(chunk.start))
            .map_err(|err| AppError::Io(format!("seek: {err}")))?;
        file.write_all(&body)
            .map_err(|err| AppError::Io(format!("write {}: {err}", opts.save_path)))?;
        checkpoint.mark_done(chunk.start);
        loaded += body.len() as u64;
        on_progress(loaded.min(length), length);
    }
    file.flush()
        .map_err(|err| AppError::Io(format!("flush: {err}")))?;
    drop(file);

    let crc64 = verify_crc(&opts.save_path, opts.expected_crc64.as_deref())?;
    Ok(DownloadOutcome {
        total: length,
        crc64,
        parts: chunks.len(),
    })
}
