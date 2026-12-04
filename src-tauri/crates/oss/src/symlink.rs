use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::{ensure_success, OssClient};
use crate::list::tag_value;
use crate::signer_v1::percent_encode_component;

pub const SYMLINK_HEADER: &str = "x-oss-symlink-target";

fn symlink_subresource() -> BTreeMap<String, String> {
    let mut query = BTreeMap::new();
    query.insert("symlink".to_string(), String::new());
    query
}

impl OssClient {
    pub async fn get_symlink(&self, bucket: &str, key: &str) -> Result<String, AppError> {
        if !self.provider().capabilities().symlink {
            return Err(AppError::Unsupported(
                "symlink is not supported by this provider".to_string(),
            ));
        }
        let client = self.for_bucket(bucket);
        let response = client
            .request(
                "GET",
                Some(key),
                &symlink_subresource(),
                BTreeMap::new(),
                None,
            )
            .await?;
        ensure_success(&response)?;
        let xml = String::from_utf8_lossy(&response.body);
        Ok(tag_value(&xml, "SymlinkTarget").unwrap_or_default())
    }

    pub async fn put_symlink(&self, bucket: &str, key: &str, target: &str) -> Result<(), AppError> {
        if !self.provider().capabilities().symlink {
            return Err(AppError::Unsupported(
                "symlink is not supported by this provider".to_string(),
            ));
        }
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidArg(
                "symlink target must not be empty".to_string(),
            ));
        }
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        headers.insert(
            SYMLINK_HEADER.to_string(),
            percent_encode_component(trimmed),
        );
        let response = client
            .request(
                "PUT",
                Some(key),
                &symlink_subresource(),
                headers,
                Some(Vec::new()),
            )
            .await?;
        ensure_success(&response)
    }
}
