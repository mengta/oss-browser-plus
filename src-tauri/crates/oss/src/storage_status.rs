use std::collections::BTreeMap;

use osb_core::AppError;
use serde_json::{json, Value};

use crate::client::OssClient;

pub fn parse_restore_info(input: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut rest = input;
    while let Some(eq) = rest.find("=\"") {
        let key_start = rest[..eq]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .map(|position| position + 1)
            .unwrap_or(0);
        let key = &rest[key_start..eq];
        let after = &rest[eq + 2..];
        let Some(quote) = after.find('"') else {
            break;
        };
        if !key.is_empty() {
            map.insert(key.to_string(), after[..quote].to_string());
        }
        rest = &after[quote + 1..];
    }
    map
}

fn storage_status_of(restore: Option<&String>) -> (u8, Option<String>) {
    let Some(header) = restore else {
        return (1, None);
    };
    let info = parse_restore_info(header);
    if info
        .get("ongoing-request")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        (2, None)
    } else {
        (3, info.get("expiry-date").cloned())
    }
}

impl OssClient {
    pub async fn load_storage_status(
        &self,
        bucket: &str,
        items: &mut [Value],
    ) -> Result<(), AppError> {
        let provider = self.provider();
        let restore_header = provider
            .restore_header()
            .ok_or_else(|| AppError::Unsupported("restore is not supported".to_string()))?;
        for item in items.iter_mut() {
            let is_file = item.get("isFile").and_then(Value::as_bool).unwrap_or(false);
            let storage_class = item
                .get("storageClass")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !is_file || !provider.supports_archive_class(storage_class) {
                continue;
            }
            let Some(path) = item.get("path").and_then(Value::as_str).map(str::to_string) else {
                continue;
            };
            match self.head_object_detail(bucket, &path).await {
                Ok((_, headers)) => {
                    let (status, expiry) = storage_status_of(headers.get(restore_header));
                    item["storageStatus"] = json!(status);
                    if let Some(expiry) = expiry {
                        item["expired_time"] = json!(expiry);
                    }
                }
                Err(_) => {
                    continue;
                }
            }
        }
        Ok(())
    }
}
