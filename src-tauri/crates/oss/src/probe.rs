use std::collections::BTreeMap;
use std::time::Duration;

use osb_core::AppError;
use serde::Serialize;

use crate::client::OssClient;
use crate::http::{error_meta, HttpClient, OssRequest, OssResponse};
use crate::provider::ProviderKind;

pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProbeResult {
    pub reachable: bool,
    #[serde(rename = "statusCode", skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
}

pub async fn probe_url(http: &HttpClient, url: &str) -> ProbeResult {
    probe_url_with_timeout(http, url, PROBE_TIMEOUT).await
}

pub async fn probe_url_with_timeout(
    http: &HttpClient,
    url: &str,
    timeout: Duration,
) -> ProbeResult {
    let request = OssRequest::new("HEAD", url);
    match tokio::time::timeout(timeout, http.send(request)).await {
        Ok(Ok(response)) => ProbeResult {
            reachable: true,
            status_code: Some(response.status),
        },
        _ => ProbeResult {
            reachable: false,
            status_code: None,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ObjectMeta {
    pub bucket: String,
    pub key: String,
    #[serde(rename = "contentLength", skip_serializing_if = "Option::is_none")]
    pub content_length: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    #[serde(rename = "lastModified", skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<String>,
    #[serde(rename = "storageClass", skip_serializing_if = "Option::is_none")]
    pub storage_class: Option<String>,
}

fn header(response: &OssResponse, name: &str) -> Option<String> {
    response.headers.get(name).cloned()
}

pub fn meta_from_response(bucket: &str, key: &str, response: &OssResponse) -> ObjectMeta {
    meta_from_response_with_provider(ProviderKind::AliyunOss, bucket, key, response)
}

pub fn meta_from_response_with_provider(
    provider: ProviderKind,
    bucket: &str,
    key: &str,
    response: &OssResponse,
) -> ObjectMeta {
    ObjectMeta {
        bucket: bucket.to_string(),
        key: key.to_string(),
        content_length: header(response, "content-length")
            .and_then(|value| value.parse::<u64>().ok()),
        etag: header(response, "etag").map(|value| value.trim_matches('"').to_string()),
        last_modified: header(response, "last-modified"),
        storage_class: provider
            .storage_class_header()
            .and_then(|name| header(response, name)),
    }
}

impl OssClient {
    pub async fn head_object(&self, bucket: &str, key: &str) -> Result<ObjectMeta, AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("HEAD", Some(key), &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        crate::client::ensure_success(&response)?;
        Ok(meta_from_response_with_provider(
            self.provider(),
            bucket,
            key,
            &response,
        ))
    }

    pub async fn head_object_detail(
        &self,
        bucket: &str,
        key: &str,
    ) -> Result<(ObjectMeta, BTreeMap<String, String>), AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("HEAD", Some(key), &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        crate::client::ensure_success(&response)?;
        Ok((
            meta_from_response_with_provider(self.provider(), bucket, key, &response),
            response.headers,
        ))
    }

    pub fn error_meta_of(&self, response: &OssResponse) -> crate::http::ErrorMeta {
        error_meta(response)
    }
}
