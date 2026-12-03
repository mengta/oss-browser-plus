use std::collections::BTreeMap;

use osb_core::AppError;
use serde::Serialize;

use crate::client::{ensure_success, OssClient};
use crate::list::{tag_blocks, tag_value, DELIMITER};

pub const LIST_ALL_MAX_KEYS: u32 = 1000;
pub const LIST_ALL_MAX_PAGES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchItem {
    #[serde(rename = "isFolder")]
    pub is_folder: bool,
    #[serde(rename = "isFile", skip_serializing_if = "Option::is_none")]
    pub is_file: Option<bool>,
    #[serde(rename = "itemType")]
    pub item_type: String,
    pub path: String,
    pub name: String,
}

impl OssClient {
    pub async fn list_all_files(
        &self,
        bucket: &str,
        prefix: &str,
        folder_only: bool,
    ) -> Result<Vec<SearchItem>, AppError> {
        let client = self.for_bucket(bucket);
        let mut dirs: Vec<SearchItem> = Vec::new();
        let mut objects: Vec<SearchItem> = Vec::new();
        let mut marker = String::new();
        let mut pages = 0usize;

        loop {
            pages += 1;
            if pages > LIST_ALL_MAX_PAGES {
                break;
            }

            let mut query = BTreeMap::new();
            query.insert("prefix".to_string(), prefix.to_string());
            query.insert("max-keys".to_string(), LIST_ALL_MAX_KEYS.to_string());
            if folder_only {
                query.insert("delimiter".to_string(), DELIMITER.to_string());
            }
            if !marker.is_empty() {
                query.insert("marker".to_string(), marker.clone());
            }

            let response = client
                .request("GET", None, &query, BTreeMap::new(), None)
                .await?;
            ensure_success(&response)?;
            let xml = String::from_utf8_lossy(&response.body);

            for block in tag_blocks(&xml, "CommonPrefixes") {
                let Some(path) = tag_value(block, "Prefix") else {
                    continue;
                };
                if path == prefix || path == DELIMITER || path.trim().is_empty() {
                    continue;
                }
                dirs.push(SearchItem {
                    is_folder: true,
                    is_file: None,
                    item_type: "folder".to_string(),
                    name: path.clone(),
                    path,
                });
            }

            let mut last_key = String::new();
            if !folder_only {
                for block in tag_blocks(&xml, "Contents") {
                    let Some(key) = tag_value(block, "Key") else {
                        continue;
                    };
                    if key == prefix && prefix.ends_with('/') {
                        continue;
                    }
                    if key.trim().is_empty() {
                        continue;
                    }
                    last_key = key.clone();
                    let name = key.strip_prefix(prefix).unwrap_or(&key).to_string();
                    objects.push(SearchItem {
                        is_folder: false,
                        is_file: Some(true),
                        item_type: "file".to_string(),
                        name,
                        path: key,
                    });
                }
            }

            let truncated = tag_value(&xml, "IsTruncated")
                .map(|value| value.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            if !truncated {
                break;
            }

            let next = tag_value(&xml, "NextMarker")
                .filter(|value| !value.is_empty())
                .or({
                    if last_key.is_empty() {
                        None
                    } else {
                        Some(last_key.clone())
                    }
                });
            match next {
                Some(value) if value != marker => marker = value,
                _ => break,
            }
        }

        dirs.extend(objects);
        Ok(dirs)
    }
}
