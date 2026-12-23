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
        let (meta, headers) = self.head_object_detail(bucket, key).await?;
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
        // UTF-8 有效性显式标记：非 UTF-8 内容按 lossy 展示但禁止静默保存，
        // 渲染层据 utf8Valid 提示乱码风险（需求 3.1 编码要求）。
        let (utf8_valid, text) = match std::str::from_utf8(&response.body) {
            Ok(s) => (true, s.to_string()),
            Err(_) => (false, String::from_utf8_lossy(&response.body).to_string()),
        };
        Ok(json!({
            "content": text,
            "utf8Valid": utf8_valid,
            "etag": meta.etag,
            "lastModified": meta.last_modified,
            "contentType": headers.get("content-type"),
            "size": meta.content_length,
        }))
    }

    fn quoted_etag(etag: &str) -> String {
        if etag.starts_with('"') {
            etag.to_string()
        } else {
            format!("\"{etag}\"")
        }
    }

    pub async fn save_content(
        &self,
        bucket: &str,
        key: &str,
        content: &str,
        is_code_save: bool,
        expected_etag: Option<&str>,
    ) -> Result<Value, AppError> {
        let (_, headers) = self.head_object_detail(bucket, key).await?;
        let mut request_headers = BTreeMap::new();
        // 条件写基准：优先使用调用方传入的编辑时基准 ETag（最后确认的云端版本），
        // 由服务端原子校验；未提供时退化为保存时刻 HEAD 的 ETag（窄竞态窗口）。
        // 头名按 Provider 选择（阿里云须 x-oss-if-match，标准 If-Match 会被忽略）。
        let etag_for_match = expected_etag
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .or_else(|| headers.get("etag").cloned());
        if let Some(etag) = etag_for_match {
            request_headers.insert(
                self.provider().if_match_header().to_string(),
                Self::quoted_etag(&etag),
            );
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

    /// Save As：将内容写入另一对象（新建或经确认覆盖）。
    /// 目标存在且未允许覆盖时返回 CONFLICT，不做静默覆盖。
    pub async fn save_object_as(
        &self,
        bucket: &str,
        key: &str,
        content: &str,
        content_type: Option<&str>,
        overwrite: bool,
    ) -> Result<Value, AppError> {
        let existed = match self.head_object_detail(bucket, key).await {
            Ok(_) => true,
            Err(error) => {
                if error.code() == "NOT_FOUND" {
                    false
                } else {
                    return Err(error);
                }
            }
        };
        if existed && !overwrite {
            return Err(AppError::Conflict(
                "target object already exists".to_string(),
            ));
        }
        let mut request_headers = BTreeMap::new();
        if let Some(value) = content_type.filter(|value| !value.trim().is_empty()) {
            request_headers.insert("content-type".to_string(), value.to_string());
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
        ensure_success(&response)?;
        Ok(json!({
            "etag": response.headers.get("etag").cloned().unwrap_or_default(),
            "existed": existed,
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
