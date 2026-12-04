use std::collections::BTreeMap;

use osb_core::AppError;
use serde_json::{json, Map, Value};

use crate::client::{ensure_success, OssClient};
use crate::list::{tag_blocks, tag_value};

pub const CONTENT_LIMIT_BYTES: u64 = crate::preview::PREVIEW_LIMIT_BYTES;

impl OssClient {
    pub async fn check_file_exists(&self, bucket: &str, key: &str) -> Result<Value, AppError> {
        let (_, headers) = self.head_object_detail(bucket, key).await?;

        let mut metadata = Map::new();
        let meta_prefix = self.provider().meta_prefix();
        for (name, value) in &headers {
            if let Some(suffix) = name.strip_prefix(meta_prefix) {
                metadata.insert(suffix.to_string(), Value::String(value.clone()));
            }
        }
        let meta = if metadata.is_empty() {
            Value::Null
        } else {
            Value::Object(metadata)
        };

        Ok(json!({
            "status": 200,
            "meta": meta,
            "headers": headers,
            "res": { "headers": headers }
        }))
    }

    pub async fn check_folder_exists(&self, bucket: &str, prefix: &str) -> Result<bool, AppError> {
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        query.insert("prefix".to_string(), prefix.to_string());
        query.insert("max-keys".to_string(), "1".to_string());
        let response = client
            .request("GET", None, &query, BTreeMap::new(), None)
            .await?;
        ensure_success(&response)?;

        let xml = String::from_utf8_lossy(&response.body);
        if let Some(count) = tag_value(&xml, "KeyCount").and_then(|value| value.parse::<u64>().ok())
        {
            return Ok(count > 0);
        }
        Ok(!tag_blocks(&xml, "Contents").is_empty())
    }

    pub async fn get_content(&self, bucket: &str, key: &str) -> Result<Value, AppError> {
        let (meta, _) = self.head_object_detail(bucket, key).await?;
        if meta.content_length.unwrap_or(0) > CONTENT_LIMIT_BYTES {
            return Err(AppError::LimitExceeded(format!(
                "object exceeds {CONTENT_LIMIT_BYTES} bytes"
            )));
        }
        let client = self.for_bucket(bucket);
        let response = client
            .request("GET", Some(key), &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        ensure_success(&response)?;
        Ok(json!({
            "content": String::from_utf8_lossy(&response.body).to_string()
        }))
    }

    pub async fn save_content(
        &self,
        bucket: &str,
        key: &str,
        content: &str,
        is_code_save: bool,
    ) -> Result<Value, AppError> {
        let (_, headers) = self.head_object_detail(bucket, key).await?;
        let mut request_headers = BTreeMap::new();
        if let Some(etag) = headers.get("etag") {
            request_headers.insert("if-match".to_string(), etag.clone());
        }
        for name in [
            "content-type",
            "cache-control",
            "content-disposition",
            "content-language",
        ] {
            if let Some(value) = headers.get(name) {
                request_headers.insert(name.to_string(), value.clone());
            }
        }
        if let Some(encoding) = headers.get("content-encoding") {
            if !(is_code_save && encoding.eq_ignore_ascii_case("gzip")) {
                request_headers.insert("content-encoding".to_string(), encoding.clone());
            }
        }
        for (name, value) in &headers {
            if name.starts_with(self.provider().meta_prefix()) {
                request_headers.insert(name.clone(), value.clone());
            }
        }

        let client = self.for_bucket(bucket);
        let response = client
            .request(
                "PUT",
                Some(key),
                &BTreeMap::new(),
                request_headers,
                Some(content.as_bytes().to_vec()),
            )
            .await?;
        if response.status == 412 {
            return Err(AppError::Conflict(
                "object changed since last read".to_string(),
            ));
        }
        ensure_success(&response)?;
        Ok(json!({
            "etag": response.headers.get("etag").cloned().unwrap_or_default()
        }))
    }

    pub async fn get_image_base64_url(&self, bucket: &str, key: &str) -> Result<Value, AppError> {
        let (meta, headers) = self.head_object_detail(bucket, key).await?;
        if meta.content_length.unwrap_or(0) > CONTENT_LIMIT_BYTES {
            return Err(AppError::LimitExceeded(format!(
                "image exceeds {CONTENT_LIMIT_BYTES} bytes"
            )));
        }
        let client = self.for_bucket(bucket);
        let response = client
            .request("GET", Some(key), &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        ensure_success(&response)?;
        let content_type = headers
            .get("content-type")
            .cloned()
            .unwrap_or_else(|| "image/jpeg".to_string());
        Ok(json!({
            "ContentType": content_type,
            "Body": response.body
        }))
    }
}
