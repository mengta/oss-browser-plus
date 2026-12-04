use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use md5::{Digest, Md5};
use osb_core::{AppError, FailureItem};
use serde::Serialize;

use crate::client::{ensure_success, OssClient};
use crate::list::{basename, tag_blocks, tag_value};

pub const DELETE_BATCH_SIZE: usize = 1000;
const LIST_PAGE_SIZE: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct BatchProgress {
    pub current: u64,
    pub total: u64,
    #[serde(rename = "errorCount")]
    pub error_count: u64,
}

impl BatchProgress {
    pub fn new() -> Self {
        Self::default()
    }

    fn record_success(&mut self, count: usize) {
        self.current += count as u64;
    }

    fn record_failure(&mut self, count: usize) {
        self.error_count += count as u64;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchItem {
    pub path: String,
    pub name: String,
    pub is_folder: bool,
    pub bucket: Option<String>,
}

impl BatchItem {
    pub fn new(path: impl Into<String>, name: impl Into<String>, is_folder: bool) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
            is_folder,
            bucket: None,
        }
    }

    pub fn with_bucket(mut self, bucket: impl Into<String>) -> Self {
        self.bucket = Some(bucket.into());
        self
    }

    fn failure(&self, message: impl Into<String>) -> FailureItem {
        FailureItem::new(
            self.path.clone(),
            self.name.clone(),
            self.is_folder,
            message,
        )
    }
}

fn cancelled(item: &BatchItem) -> FailureItem {
    item.failure("User cancelled")
}

fn join_key(target: &str, name: &str) -> String {
    let base = target.trim_end_matches('/');
    if base.is_empty() {
        name.to_string()
    } else if name.is_empty() {
        format!("{base}/")
    } else {
        format!("{base}/{name}")
    }
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn encode_copy_source_key(key: &str) -> String {
    let mut encoded = String::new();
    for byte in key.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }
    encoded
}

fn delete_body(keys: &[String]) -> String {
    let mut xml =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Delete><Quiet>false</Quiet>");
    for key in keys {
        xml.push_str("<Object><Key>");
        xml.push_str(&escape_xml(key));
        xml.push_str("</Key></Object>");
    }
    xml.push_str("</Delete>");
    xml
}

fn content_md5(body: &str) -> String {
    BASE64.encode(Md5::digest(body.as_bytes()))
}

fn parse_delete_errors(xml: &str) -> Vec<FailureItem> {
    tag_blocks(xml, "Error")
        .into_iter()
        .filter_map(|block| {
            let key = tag_value(block, "Key")?;
            let message =
                tag_value(block, "Message").unwrap_or_else(|| "delete object failed".to_string());
            Some(FailureItem::new(&key, basename(&key), false, message))
        })
        .collect()
}

impl OssClient {
    pub async fn create_folder(&self, bucket: &str, key: &str) -> Result<(), AppError> {
        if !key.ends_with('/') {
            return Err(AppError::InvalidArg(
                "folder key must end with '/'".to_string(),
            ));
        }
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        headers.insert("content-length".to_string(), "0".to_string());
        let response = client
            .request(
                "PUT",
                Some(key),
                &BTreeMap::new(),
                headers,
                Some(Vec::new()),
            )
            .await?;
        ensure_success(&response)
    }

    pub async fn copy_object(
        &self,
        source_bucket: &str,
        source_key: &str,
        target_bucket: &str,
        target_key: &str,
    ) -> Result<(), AppError> {
        let client = self.for_bucket(target_bucket);
        let copy_source_header = self
            .provider()
            .copy_source_header()
            .ok_or_else(|| AppError::Unsupported("copy is not supported".to_string()))?;
        let mut headers = BTreeMap::new();
        headers.insert(
            copy_source_header.to_string(),
            format!("/{}/{}", source_bucket, encode_copy_source_key(source_key)),
        );
        let response = client
            .request(
                "PUT",
                Some(target_key),
                &BTreeMap::new(),
                headers,
                Some(Vec::new()),
            )
            .await?;
        ensure_success(&response)
    }

    pub async fn move_file(
        &self,
        bucket: &str,
        old_key: &str,
        new_key: &str,
        is_copy: bool,
    ) -> Result<(), AppError> {
        self.copy_object(bucket, old_key, bucket, new_key).await?;
        if !is_copy {
            self.delete_object(bucket, old_key).await?;
        }
        Ok(())
    }

    pub async fn delete_object(&self, bucket: &str, key: &str) -> Result<(), AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("DELETE", Some(key), &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        ensure_success(&response)
    }

    async fn delete_multi_chunk(
        &self,
        bucket: &str,
        keys: &[String],
    ) -> Result<Vec<FailureItem>, AppError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let client = self.for_bucket(bucket);
        let body = delete_body(keys);
        let mut query = BTreeMap::new();
        query.insert("delete".to_string(), String::new());
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_string(), "application/xml".to_string());
        headers.insert("content-md5".to_string(), content_md5(&body));
        let response = client
            .request("POST", None, &query, headers, Some(body.into_bytes()))
            .await?;
        ensure_success(&response)?;
        Ok(parse_delete_errors(&String::from_utf8_lossy(
            &response.body,
        )))
    }

    pub async fn delete_multi_files(
        &self,
        bucket: &str,
        keys: &[String],
    ) -> Result<Vec<FailureItem>, AppError> {
        let mut failures = Vec::new();
        for chunk in keys.chunks(DELETE_BATCH_SIZE) {
            failures.extend(self.delete_multi_chunk(bucket, chunk).await?);
        }
        Ok(failures)
    }

    async fn list_prefix_keys(&self, bucket: &str, prefix: &str) -> Result<Vec<String>, AppError> {
        let client = self.for_bucket(bucket);
        let mut keys = Vec::new();
        let mut marker = String::new();
        loop {
            let mut query = BTreeMap::new();
            query.insert("prefix".to_string(), prefix.to_string());
            query.insert("max-keys".to_string(), LIST_PAGE_SIZE.to_string());
            if !marker.is_empty() {
                query.insert("marker".to_string(), marker.clone());
            }
            let response = client
                .request("GET", None, &query, BTreeMap::new(), None)
                .await?;
            ensure_success(&response)?;
            let xml = String::from_utf8_lossy(&response.body).to_string();

            let mut last_key = String::new();
            for block in tag_blocks(&xml, "Contents") {
                if let Some(key) = tag_value(block, "Key") {
                    last_key = key.clone();
                    keys.push(key);
                }
            }

            let truncated = tag_value(&xml, "IsTruncated")
                .map(|value| value.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            if !truncated {
                break;
            }
            let next = tag_value(&xml, "NextMarker")
                .filter(|value| !value.is_empty())
                .unwrap_or(last_key);
            if next.is_empty() || next == marker {
                break;
            }
            marker = next;
        }
        Ok(keys)
    }

    async fn delete_folder_inner<F>(
        &self,
        bucket: &str,
        prefix: &str,
        stop: &AtomicBool,
        progress: &mut BatchProgress,
        notify: &mut F,
    ) -> Result<Vec<FailureItem>, AppError>
    where
        F: FnMut(&BatchProgress) + Send,
    {
        let mut failures = Vec::new();
        if stop.load(Ordering::SeqCst) {
            failures.push(FailureItem::new(
                prefix,
                basename(prefix),
                true,
                "User cancelled",
            ));
            return Ok(failures);
        }

        let keys = self.list_prefix_keys(bucket, prefix).await?;
        progress.total += keys.len() as u64;
        notify(progress);

        for chunk in keys.chunks(DELETE_BATCH_SIZE) {
            if stop.load(Ordering::SeqCst) {
                failures.push(FailureItem::new(
                    prefix,
                    basename(prefix),
                    true,
                    "User cancelled",
                ));
                break;
            }
            match self.delete_multi_chunk(bucket, chunk).await {
                Ok(chunk_failures) => {
                    let failed = chunk_failures.len();
                    progress.record_success(chunk.len() - failed);
                    progress.record_failure(failed);
                    failures.extend(chunk_failures);
                }
                Err(error) => {
                    progress.record_failure(chunk.len());
                    for key in chunk {
                        failures.push(FailureItem::new(key, basename(key), false, error.message()));
                    }
                }
            }
            notify(progress);
        }
        Ok(failures)
    }

    pub async fn delete_folder<F>(
        &self,
        bucket: &str,
        prefix: &str,
        stop: &AtomicBool,
        progress: &mut BatchProgress,
        notify: &mut F,
    ) -> Result<Vec<FailureItem>, AppError>
    where
        F: FnMut(&BatchProgress) + Send,
    {
        self.delete_folder_inner(bucket, prefix, stop, progress, notify)
            .await
    }

    pub async fn delete_files<F>(
        &self,
        bucket: &str,
        items: &[BatchItem],
        stop: &AtomicBool,
        progress: &mut BatchProgress,
        notify: &mut F,
    ) -> Vec<FailureItem>
    where
        F: FnMut(&BatchProgress) + Send,
    {
        let mut failures = Vec::new();
        let files: Vec<&BatchItem> = items.iter().filter(|item| !item.is_folder).collect();
        let folders: Vec<&BatchItem> = items
            .iter()
            .filter(|item| item.is_folder && !item.path.is_empty())
            .collect();

        progress.total += files.len() as u64;
        notify(progress);

        for folder in folders {
            match self
                .delete_folder_inner(bucket, &folder.path, stop, progress, notify)
                .await
            {
                Ok(mut inner) => failures.append(&mut inner),
                Err(error) => {
                    progress.record_failure(1);
                    failures.push(folder.failure(error.message()));
                }
            }
            notify(progress);
        }

        if !files.is_empty() {
            if stop.load(Ordering::SeqCst) {
                failures.extend(files.iter().map(|item| cancelled(item)));
            } else {
                for chunk in files.chunks(DELETE_BATCH_SIZE) {
                    if stop.load(Ordering::SeqCst) {
                        failures.extend(chunk.iter().map(|item| cancelled(item)));
                        break;
                    }
                    let key_chunk: Vec<String> =
                        chunk.iter().map(|item| item.path.clone()).collect();
                    match self.delete_multi_chunk(bucket, &key_chunk).await {
                        Ok(chunk_failures) => {
                            let failed = chunk_failures.len();
                            progress.record_success(chunk.len() - failed);
                            progress.record_failure(failed);
                            failures.extend(chunk_failures);
                        }
                        Err(error) => {
                            progress.record_failure(chunk.len());
                            for item in chunk {
                                failures.push(item.failure(error.message()));
                            }
                        }
                    }
                    notify(progress);
                }
            }
        }
        failures
    }

    #[allow(clippy::too_many_arguments)]
    async fn copy_folder_inner<F>(
        &self,
        source_bucket: &str,
        prefix: &str,
        target_bucket: &str,
        target_prefix: &str,
        remove_after_copy: bool,
        stop: &AtomicBool,
        progress: &mut BatchProgress,
        notify: &mut F,
        failures: &mut Vec<FailureItem>,
    ) -> Result<(), AppError>
    where
        F: FnMut(&BatchProgress) + Send,
    {
        let keys = self.list_prefix_keys(source_bucket, prefix).await?;
        let empty_folder = keys.len() == 1 && keys[0] == prefix;
        for key in keys.iter() {
            if stop.load(Ordering::SeqCst) {
                failures.push(FailureItem::new(
                    prefix,
                    basename(prefix),
                    true,
                    "User cancelled",
                ));
                return Ok(());
            }
            if key == prefix && !empty_folder {
                continue;
            }
            let relative = key.strip_prefix(prefix).unwrap_or(key).to_string();
            let target_key = join_key(target_prefix, &relative);
            progress.total += 1;
            match self
                .copy_object(source_bucket, key, target_bucket, &target_key)
                .await
            {
                Ok(()) => {
                    progress.record_success(1);
                    if remove_after_copy && key != prefix {
                        if let Err(error) = self.delete_object(source_bucket, key).await {
                            progress.record_failure(1);
                            failures.push(FailureItem::new(
                                key,
                                basename(key),
                                false,
                                error.message(),
                            ));
                        }
                    }
                }
                Err(error) => {
                    progress.record_failure(1);
                    failures.push(FailureItem::new(key, basename(key), false, error.message()));
                }
            }
            notify(progress);
        }

        if remove_after_copy && failures.is_empty() {
            let _ = self.delete_object(source_bucket, prefix).await;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn copy_files<F>(
        &self,
        items: &[BatchItem],
        target_bucket: &str,
        target_key: &str,
        remove_after_copy: bool,
        rename_key: &str,
        stop: &AtomicBool,
        progress: &mut BatchProgress,
        notify: &mut F,
    ) -> Result<Vec<FailureItem>, AppError>
    where
        F: FnMut(&BatchProgress) + Send,
    {
        let mut failures = Vec::new();
        progress.total += items.len() as u64;
        notify(progress);

        for item in items {
            if stop.load(Ordering::SeqCst) {
                failures.push(cancelled(item));
                break;
            }
            let source_bucket = match item.bucket.as_deref() {
                Some(bucket) if !bucket.trim().is_empty() => bucket.to_string(),
                _ => {
                    progress.record_failure(1);
                    failures.push(item.failure("source bucket is required"));
                    continue;
                }
            };

            if item.is_folder {
                progress.total = progress.total.saturating_sub(1);
                let target_prefix = if rename_key.is_empty() {
                    join_key(target_key, &item.name)
                } else {
                    rename_key.trim_end_matches('/').to_string()
                };
                if let Err(error) = self
                    .copy_folder_inner(
                        &source_bucket,
                        &item.path,
                        target_bucket,
                        &target_prefix,
                        remove_after_copy,
                        stop,
                        progress,
                        notify,
                        &mut failures,
                    )
                    .await
                {
                    progress.record_failure(1);
                    failures.push(item.failure(error.message()));
                }
            } else {
                let to_key = if rename_key.is_empty() {
                    join_key(target_key, &item.name)
                } else {
                    rename_key.to_string()
                };
                match self
                    .copy_object(&source_bucket, &item.path, target_bucket, &to_key)
                    .await
                {
                    Ok(()) => {
                        progress.record_success(1);
                        if remove_after_copy {
                            if let Err(error) = self.delete_object(&source_bucket, &item.path).await
                            {
                                progress.record_failure(1);
                                failures.push(item.failure(error.message()));
                            }
                        }
                    }
                    Err(error) => {
                        progress.record_failure(1);
                        failures.push(item.failure(error.message()));
                    }
                }
            }
            notify(progress);
        }
        Ok(failures)
    }
}
