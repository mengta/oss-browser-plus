use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::{ensure_success, OssClient};

pub const DEFAULT_RESTORE_DAYS: u32 = 7;

fn restore_subresource() -> BTreeMap<String, String> {
    let mut query = BTreeMap::new();
    query.insert("restore".to_string(), String::new());
    query
}

impl OssClient {
    pub async fn restore_file(&self, bucket: &str, key: &str, days: u32) -> Result<(), AppError> {
        if !self.provider().capabilities().restore {
            return Err(AppError::Unsupported(
                "restore is not supported by this provider".to_string(),
            ));
        }
        if days == 0 {
            return Err(AppError::InvalidArg(
                "restore days must be greater than 0".to_string(),
            ));
        }
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_string(), "application/xml".to_string());
        let body = format!("<RestoreRequest><Days>{days}</Days></RestoreRequest>");
        let response = client
            .request(
                "POST",
                Some(key),
                &restore_subresource(),
                headers,
                Some(body.into_bytes()),
            )
            .await?;
        ensure_success(&response)
    }
}
