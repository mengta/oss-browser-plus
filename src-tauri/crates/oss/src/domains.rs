use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::{ensure_success, OssClient};
use crate::http::status_error;
use crate::list::{tag_blocks, tag_value};

pub const ACCELERATE_DOMAINS: [&str; 2] = [
    "oss-accelerate.aliyuncs.com",
    "oss-accelerate-overseas.aliyuncs.com",
];

impl OssClient {
    pub async fn list_all_custom_domains(&self, bucket: &str) -> Result<Vec<String>, AppError> {
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        query.insert("cname".to_string(), String::new());
        let response = client
            .request("GET", None, &query, BTreeMap::new(), None)
            .await?;
        ensure_success(&response)?;
        let xml = String::from_utf8_lossy(&response.body);
        let mut domains = Vec::new();
        for block in tag_blocks(&xml, "Cname") {
            if let Some(domain) = tag_value(block, "Domain") {
                if !domain.trim().is_empty() {
                    domains.push(domain);
                }
            }
        }
        Ok(domains)
    }

    pub async fn list_usable_accelerate_domains(&self, bucket: &str) -> Vec<String> {
        let endpoint = self
            .endpoint()
            .clone()
            .with_accelerate(true)
            .with_bucket(bucket.to_string());
        let client = self.clone_with_endpoint(endpoint);
        let mut query = BTreeMap::new();
        query.insert("max-keys".to_string(), "1".to_string());
        match client
            .request("GET", None, &query, BTreeMap::new(), None)
            .await
        {
            Ok(response) if status_error(&response).is_none() => ACCELERATE_DOMAINS
                .iter()
                .map(|domain| domain.to_string())
                .collect(),
            _ => Vec::new(),
        }
    }
}
