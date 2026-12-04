use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use osb_core::AppError;

use crate::client::OssClient;
use crate::endpoint::{build_path, canonical_resource, host};
use crate::signer::{signer_for, SignContext};
use crate::signer_v1::{percent_encode_component, sign, SignInput};

pub const MIN_EXPIRES_SECONDS: u64 = 1;
pub const MAX_EXPIRES_SECONDS: u64 = 7 * 24 * 3600;
pub const DEFAULT_EXPIRES_SECONDS: u64 = 60;

impl OssClient {
    pub fn signature_url(
        &self,
        key: &str,
        expires_seconds: u64,
        process: Option<&str>,
    ) -> Result<String, AppError> {
        if !(MIN_EXPIRES_SECONDS..=MAX_EXPIRES_SECONDS).contains(&expires_seconds) {
            return Err(AppError::InvalidArg(format!(
                "expires must be between {MIN_EXPIRES_SECONDS} and {MAX_EXPIRES_SECONDS} seconds"
            )));
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| AppError::Internal(error.to_string()))?
            .as_secs();
        let expires = (now + expires_seconds).to_string();
        let process = process.map(str::trim).filter(|value| !value.is_empty());

        let bucket = self.endpoint().bucket.clone().unwrap_or_default();
        let mut object_key = key.trim_start_matches('/').to_string();
        if !bucket.is_empty() {
            let prefix = format!("{bucket}/");
            if let Some(rest) = object_key.strip_prefix(&prefix) {
                object_key = rest.to_string();
            }
        }

        if !self.provider().is_aliyun() {
            let path = build_path(self.endpoint(), Some(&object_key));
            let scheme = if self.endpoint().secure {
                "https"
            } else {
                "http"
            };
            let region = self
                .endpoint()
                .region
                .clone()
                .or_else(|| {
                    self.provider()
                        .region_from_endpoint(&self.endpoint().endpoint)
                })
                .unwrap_or_else(|| self.provider().default_region().to_string());
            let request_host = host(self.endpoint());
            let query = BTreeMap::new();
            let headers = BTreeMap::new();
            return signer_for(self.provider()).presign(
                self.credentials(),
                &SignContext {
                    method: "GET",
                    scheme,
                    host: &request_host,
                    path: &path,
                    query: &query,
                    headers: &headers,
                    body: None,
                    region: &region,
                    bucket: self.endpoint().bucket.as_deref(),
                    key: Some(&object_key),
                },
                expires_seconds,
            );
        }

        // URL 使用虚拟主机样式（bucket 在 host）；签名资源必须含 bucket，且 key 用原始值。
        let path = build_path(self.endpoint(), Some(&object_key));
        let resource_path = canonical_resource(self.endpoint(), Some(&object_key));
        let mut parameters = BTreeMap::new();
        if let Some(process) = process {
            parameters.insert("x-oss-process".to_string(), process.to_string());
        }
        let headers = BTreeMap::new();
        let credentials = self.credentials();
        let signed = sign(&SignInput {
            method: "GET",
            resource_path: &resource_path,
            headers: &headers,
            parameters: &parameters,
            expires: Some(&expires),
            access_key_id: &credentials.access_key_id,
            access_key_secret: &credentials.access_key_secret,
        });

        let scheme = if self.endpoint().secure {
            "https"
        } else {
            "http"
        };
        let mut url = format!(
            "{scheme}://{}{path}?OSSAccessKeyId={}&Expires={expires}&Signature={}",
            host(self.endpoint()),
            percent_encode_component(&credentials.access_key_id),
            percent_encode_component(&signed.signature)
        );
        if let Some(process) = process {
            url.push_str("&x-oss-process=");
            url.push_str(&percent_encode_component(process));
        }
        Ok(url)
    }
}
