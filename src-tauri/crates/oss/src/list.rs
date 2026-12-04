use std::collections::BTreeMap;

use osb_core::AppError;
use serde::Serialize;

use crate::client::OssClient;

pub const DEFAULT_MAX_KEYS: u32 = 500;
pub const DELIMITER: &str = "/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListItem {
    #[serde(rename = "isFolder")]
    pub is_folder: bool,
    #[serde(rename = "isFile", skip_serializing_if = "Option::is_none")]
    pub is_file: Option<bool>,
    #[serde(rename = "itemType")]
    pub item_type: String,
    pub path: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(rename = "lastModified", skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    #[serde(rename = "storageClass", skip_serializing_if = "Option::is_none")]
    pub storage_class: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListResult {
    pub items: Vec<ListItem>,
    pub marker: Option<String>,
    pub truncated: bool,
}

pub(crate) fn tag_value(fragment: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = fragment.find(&open)? + open.len();
    let end = fragment[start..].find(&close)? + start;
    Some(fragment[start..end].trim().to_string())
}

pub(crate) fn tag_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut cursor = 0;
    while let Some(start_relative) = xml[cursor..].find(&open) {
        let start = cursor + start_relative + open.len();
        let Some(end_relative) = xml[start..].find(&close) else {
            break;
        };
        let end = start + end_relative;
        blocks.push(&xml[start..end]);
        cursor = end + close.len();
    }
    blocks
}

pub fn basename(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rsplit('/').next() {
        Some(last) if !last.is_empty() => last.to_string(),
        _ => trimmed.to_string(),
    }
}

pub fn parse_list_objects(xml: &str, prefix: &str) -> ListResult {
    let mut items = Vec::new();

    for block in tag_blocks(xml, "CommonPrefixes") {
        let Some(path) = tag_value(block, "Prefix") else {
            continue;
        };
        if path == prefix || path == DELIMITER || path.trim().is_empty() {
            continue;
        }
        items.push(ListItem {
            is_folder: true,
            is_file: None,
            item_type: "folder".to_string(),
            name: basename(&path),
            path: path.clone(),
            size: None,
            last_modified: None,
            etag: None,
            storage_class: None,
        });
    }

    for block in tag_blocks(xml, "Contents") {
        let Some(key) = tag_value(block, "Key") else {
            continue;
        };
        if key == prefix && prefix.ends_with('/') {
            continue;
        }
        if key.trim().is_empty() {
            continue;
        }
        items.push(ListItem {
            is_folder: false,
            is_file: Some(true),
            item_type: "file".to_string(),
            name: basename(&key),
            path: key,
            size: tag_value(block, "Size").and_then(|value| value.parse::<u64>().ok()),
            last_modified: tag_value(block, "LastModified"),
            etag: tag_value(block, "ETag").map(|value| value.trim_matches('"').to_string()),
            storage_class: tag_value(block, "StorageClass"),
        });
    }

    let truncated = tag_value(xml, "IsTruncated")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let next_marker = tag_value(xml, "NextMarker").or_else(|| {
        if truncated {
            items
                .iter()
                .rev()
                .find(|item| !item.is_folder)
                .map(|item| item.path.clone())
        } else {
            None
        }
    });

    ListResult {
        items,
        marker: next_marker,
        truncated,
    }
}

impl OssClient {
    pub async fn list_files(
        &self,
        bucket: &str,
        prefix: &str,
        marker: &str,
        max_keys: u32,
    ) -> Result<ListResult, AppError> {
        let client = self.for_bucket(bucket);
        let mut query = BTreeMap::new();
        // 空 prefix 不发送：避免部分服务商（COS）对无值 query 参数返回 InvalidArgument。
        // 省略 prefix 与传空前缀在 OSS/COS/S3 语义上等价。
        if !prefix.is_empty() {
            query.insert("prefix".to_string(), prefix.to_string());
        }
        query.insert("delimiter".to_string(), DELIMITER.to_string());
        query.insert("max-keys".to_string(), max_keys.clamp(1, 1000).to_string());
        if !marker.is_empty() {
            query.insert("marker".to_string(), marker.to_string());
        }

        let response = client
            .request("GET", None, &query, BTreeMap::new(), None)
            .await?;
        crate::client::ensure_success(&response)?;
        Ok(parse_list_objects(
            &String::from_utf8_lossy(&response.body),
            prefix,
        ))
    }
}
