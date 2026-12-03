use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::{ensure_success, OssClient};
use crate::list::tag_value;

fn parse_upload_id(xml: &str) -> String {
    tag_value(xml, "UploadId").unwrap_or_default()
}

impl OssClient {
    /// 简单 PUT 整对象（单分片/小文件上传）。
    pub async fn put_object_bytes(
        &self,
        bucket: &str,
        key: &str,
        body: Vec<u8>,
        content_type: Option<&str>,
    ) -> Result<(), AppError> {
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        if let Some(content_type) = content_type {
            headers.insert("content-type".to_string(), content_type.to_string());
        }
        let response = client
            .request("PUT", Some(key), &BTreeMap::new(), headers, Some(body))
            .await?;
        ensure_success(&response)
    }

    pub async fn initiate_multipart_upload(
        &self,
        bucket: &str,
        key: &str,
        content_type: Option<&str>,
    ) -> Result<String, AppError> {
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        query.insert("uploads".to_string(), String::new());
        let mut headers = BTreeMap::new();
        if let Some(content_type) = content_type {
            headers.insert("content-type".to_string(), content_type.to_string());
        }
        let response = client
            .request("POST", Some(key), &query, headers, Some(Vec::new()))
            .await?;
        ensure_success(&response)?;
        let xml = String::from_utf8_lossy(&response.body);
        let upload_id = parse_upload_id(&xml);
        if upload_id.is_empty() {
            return Err(AppError::Internal(
                "initiate multipart upload returned no UploadId".to_string(),
            ));
        }
        Ok(upload_id)
    }

    pub async fn upload_part(
        &self,
        bucket: &str,
        key: &str,
        upload_id: &str,
        part_number: u32,
        body: Vec<u8>,
    ) -> Result<String, AppError> {
        if part_number == 0 {
            return Err(AppError::InvalidArg("part number must be >= 1".to_string()));
        }
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        query.insert("partNumber".to_string(), part_number.to_string());
        query.insert("uploadId".to_string(), upload_id.to_string());
        let response = client
            .request("PUT", Some(key), &query, BTreeMap::new(), Some(body))
            .await?;
        ensure_success(&response)?;
        response
            .headers
            .get("etag")
            .cloned()
            .ok_or_else(|| AppError::Internal("upload part returned no ETag".to_string()))
    }

    pub async fn complete_multipart_upload(
        &self,
        bucket: &str,
        key: &str,
        upload_id: &str,
        parts: &[(u32, String)],
    ) -> Result<(), AppError> {
        if parts.is_empty() {
            return Err(AppError::InvalidArg("parts must not be empty".to_string()));
        }
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        query.insert("uploadId".to_string(), upload_id.to_string());
        let mut body = String::from("<CompleteMultipartUpload>");
        for (number, etag) in parts {
            body.push_str(&format!(
                "<Part><PartNumber>{number}</PartNumber><ETag>{etag}</ETag></Part>"
            ));
        }
        body.push_str("</CompleteMultipartUpload>");
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_string(), "application/xml".to_string());
        let response = client
            .request("POST", Some(key), &query, headers, Some(body.into_bytes()))
            .await?;
        ensure_success(&response)
    }

    pub async fn abort_multipart_upload(
        &self,
        bucket: &str,
        key: &str,
        upload_id: &str,
    ) -> Result<(), AppError> {
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        query.insert("uploadId".to_string(), upload_id.to_string());
        let response = client
            .request("DELETE", Some(key), &query, BTreeMap::new(), None)
            .await?;
        ensure_success(&response)
    }
}
