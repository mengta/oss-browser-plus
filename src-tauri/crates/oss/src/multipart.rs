use std::collections::BTreeMap;

use osb_core::{AppError, FailureItem};
use serde_json::{json, Value};

use crate::client::{ensure_success, OssClient};
use crate::list::{tag_blocks, tag_value};

pub const MAX_UPLOADS: u32 = 100;

impl OssClient {
    pub async fn list_all_uploads(&self, bucket: &str) -> Result<Vec<Value>, AppError> {
        let client = self.for_bucket(bucket);
        let mut uploads = Vec::new();
        let mut key_marker = String::new();
        let mut upload_id_marker = String::new();

        loop {
            let mut query = BTreeMap::new();
            query.insert("uploads".to_string(), String::new());
            query.insert("max-uploads".to_string(), MAX_UPLOADS.to_string());
            if !key_marker.is_empty() {
                query.insert("key-marker".to_string(), key_marker.clone());
            }
            if !upload_id_marker.is_empty() {
                query.insert("upload-id-marker".to_string(), upload_id_marker.clone());
            }
            let response = client
                .request("GET", None, &query, BTreeMap::new(), None)
                .await?;
            ensure_success(&response)?;
            let xml = String::from_utf8_lossy(&response.body).to_string();

            for block in tag_blocks(&xml, "Upload") {
                let Some(key) = tag_value(block, "Key") else {
                    continue;
                };
                let upload_id = tag_value(block, "UploadId").unwrap_or_default();
                uploads.push(json!({
                    "name": key,
                    "key": key,
                    "uploadId": upload_id,
                    "initiated": tag_value(block, "Initiated"),
                    "storageClass": tag_value(block, "StorageClass"),
                }));
            }

            let truncated = tag_value(&xml, "IsTruncated")
                .map(|value| value.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            if !truncated {
                break;
            }
            let next_key = tag_value(&xml, "NextKeyMarker").unwrap_or_default();
            let next_upload = tag_value(&xml, "NextUploadIdMarker").unwrap_or_default();
            if next_key.is_empty() && next_upload.is_empty() {
                break;
            }
            if next_key == key_marker && next_upload == upload_id_marker {
                break;
            }
            key_marker = next_key;
            upload_id_marker = next_upload;
        }
        Ok(uploads)
    }

    pub async fn abort_uploads(
        &self,
        bucket: &str,
        uploads: &[(String, String)],
    ) -> Vec<FailureItem> {
        let client = self.for_bucket(bucket);
        let mut failures = Vec::new();
        for (key, upload_id) in uploads {
            let mut query = BTreeMap::new();
            query.insert("uploadId".to_string(), upload_id.clone());
            let result = client
                .request("DELETE", Some(key), &query, BTreeMap::new(), None)
                .await;
            let message = match result {
                Ok(response) => match ensure_success(&response) {
                    Ok(()) => None,
                    Err(error) => Some(error.message()),
                },
                Err(error) => Some(error.message()),
            };
            if let Some(message) = message {
                failures.push(FailureItem::new(
                    key.clone(),
                    key.rsplit('/').next().unwrap_or(key.as_str()),
                    false,
                    message,
                ));
            }
        }
        failures
    }

    pub async fn abort_all_uploads(&self, bucket: &str) -> Result<Vec<FailureItem>, AppError> {
        let uploads = self.list_all_uploads(bucket).await?;
        let pairs: Vec<(String, String)> = uploads
            .iter()
            .filter_map(|upload| {
                let key = upload.get("name").and_then(Value::as_str)?;
                let upload_id = upload.get("uploadId").and_then(Value::as_str)?;
                Some((key.to_string(), upload_id.to_string()))
            })
            .collect();
        Ok(self.abort_uploads(bucket, &pairs).await)
    }
}
