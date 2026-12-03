//! 断点续传检查点：上传复用 uploadId + 已完成分片跳过；下载记录已完成区间。
//! 原子写盘（临时文件 + rename），损坏则视为无断点按新任务处理。

use std::fs;
use std::path::Path;

use osb_core::AppError;
use serde::{Deserialize, Serialize};

use crate::chunk::Chunk;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartState {
    pub part_number: u32,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub loaded: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UploadCheckpoint {
    #[serde(rename = "uploadId", default)]
    pub upload_id: Option<String>,
    #[serde(rename = "chunkSize", default)]
    pub chunk_size: u64,
    #[serde(default)]
    pub chunks: Vec<Chunk>,
    #[serde(default)]
    pub parts: Vec<PartState>,
}

impl UploadCheckpoint {
    pub fn is_part_done(&self, part_number: u32) -> bool {
        self.parts
            .iter()
            .any(|part| part.part_number == part_number && part.etag.is_some())
    }

    pub fn done_part_numbers(&self) -> Vec<u32> {
        self.parts
            .iter()
            .filter(|part| part.etag.is_some())
            .map(|part| part.part_number)
            .collect()
    }

    pub fn mark_part(&mut self, part_number: u32, etag: String, loaded: u64) {
        if let Some(existing) = self
            .parts
            .iter_mut()
            .find(|part| part.part_number == part_number)
        {
            existing.etag = Some(etag);
            existing.loaded = loaded;
        } else {
            self.parts.push(PartState {
                part_number,
                etag: Some(etag),
                loaded,
            });
        }
    }

    pub fn part_etag(&self, part_number: u32) -> Option<String> {
        self.parts
            .iter()
            .find(|part| part.part_number == part_number)
            .and_then(|part| part.etag.clone())
    }

    pub fn set_upload_id(&mut self, upload_id: &str) {
        self.upload_id = Some(upload_id.to_string());
    }

    pub fn load(path: &Path) -> Option<Self> {
        let raw = fs::read(path).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        atomic_write_json(path, self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadCheckpoint {
    #[serde(rename = "chunkSize", default)]
    pub chunk_size: u64,
    #[serde(default)]
    pub chunks: Vec<Chunk>,
    #[serde(rename = "doneStarts", default)]
    pub done_starts: Vec<u64>,
}

impl DownloadCheckpoint {
    pub fn is_done(&self, start: u64) -> bool {
        self.done_starts.contains(&start)
    }

    pub fn mark_done(&mut self, start: u64) {
        if !self.done_starts.contains(&start) {
            self.done_starts.push(start);
        }
    }

    pub fn load(path: &Path) -> Option<Self> {
        let raw = fs::read(path).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        atomic_write_json(path, self)
    }
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let data = serde_json::to_vec(value)
        .map_err(|error| AppError::Internal(format!("serialize checkpoint: {error}")))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| AppError::Io(format!("create checkpoint dir: {error}")))?;
        }
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, &data).map_err(|error| AppError::Io(format!("write checkpoint: {error}")))?;
    fs::rename(&tmp, path).map_err(|error| AppError::Io(format!("rename checkpoint: {error}")))?;
    Ok(())
}
