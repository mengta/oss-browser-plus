use std::collections::BTreeMap;

use osb_core::AppError;
use serde::Serialize;

use crate::client::OssClient;
use crate::http::status_error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BucketInfo {
    pub name: String,
    #[serde(rename = "creationDate", skip_serializing_if = "Option::is_none")]
    pub creation_date: Option<String>,
    #[serde(rename = "location", skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(rename = "region", skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BucketPage {
    pub buckets: Vec<BucketInfo>,
    pub truncated: bool,
    pub next_marker: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListBucketsResult {
    pub buckets: Vec<BucketInfo>,
    pub restricted: bool,
    pub restricted_message: Option<String>,
}

fn tag_value(fragment: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = fragment.find(&open)? + open.len();
    let end = fragment[start..].find(&close)? + start;
    Some(fragment[start..end].trim().to_string())
}

fn tag_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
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

pub fn parse_list_buckets(xml: &str) -> BucketPage {
    let mut buckets = Vec::new();
    for block in tag_blocks(xml, "Bucket") {
        if let Some(name) = tag_value(block, "Name") {
            let location = tag_value(block, "Location");
            buckets.push(BucketInfo {
                name,
                creation_date: tag_value(block, "CreationDate"),
                region: location.clone(),
                location,
            });
        }
    }
    let truncated = tag_value(xml, "IsTruncated")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    BucketPage {
        buckets,
        truncated,
        next_marker: tag_value(xml, "NextMarker"),
    }
}

pub fn error_code(xml: &str) -> Option<String> {
    tag_value(xml, "Code")
}

pub fn merge_bucket_pages(pages: &[&str]) -> Vec<BucketInfo> {
    let mut merged: Vec<BucketInfo> = Vec::new();
    for page in pages {
        for bucket in parse_list_buckets(page).buckets {
            if !merged.iter().any(|existing| existing.name == bucket.name) {
                merged.push(bucket);
            }
        }
    }
    merged
}

impl OssClient {
    pub async fn list_all_buckets(&self) -> Result<ListBucketsResult, AppError> {
        let mut buckets = Vec::new();
        let mut marker: Option<String> = None;

        loop {
            let mut query = BTreeMap::new();
            if let Some(current) = &marker {
                query.insert("marker".to_string(), current.clone());
            }
            let response = self
                .request("GET", None, &query, BTreeMap::new(), None)
                .await?;
            let body = String::from_utf8_lossy(&response.body).to_string();

            if response.status == 403 {
                // 仅真正的权限拒绝（受限账号可登录、预设 ossPath 访问）按 restricted 放行；
                // InvalidAccessKeyId / SignatureDoesNotMatch 等鉴权失败同为 HTTP 403，
                // 必须按真实错误返回，否则 region 探测会误报绿点、登录放行后列表页请求全部失败。
                let code = error_code(&body);
                let is_denied = code
                    .as_deref()
                    .map(|c| c.eq_ignore_ascii_case("AccessDenied"))
                    .unwrap_or(true); // 无 Error/Code 的 403 沿用既有受限放行语义
                if is_denied {
                    return Ok(ListBucketsResult {
                        buckets,
                        restricted: true,
                        restricted_message: Some(body),
                    });
                }
                if code
                    .as_deref()
                    .map(|c| c.eq_ignore_ascii_case("InvalidAccessKeyId"))
                    .unwrap_or(false)
                {
                    return Err(AppError::InvalidAccessKeyId(body));
                }
                return Err(AppError::NoPermission(body));
            }
            if let Some(error) = status_error(&response) {
                return Err(error);
            }

            let page = parse_list_buckets(&body);
            buckets.extend(page.buckets);
            if !page.truncated {
                break;
            }
            match page.next_marker {
                Some(next) if marker.as_deref() != Some(next.as_str()) => marker = Some(next),
                _ => break,
            }
        }

        Ok(ListBucketsResult {
            buckets,
            restricted: false,
            restricted_message: None,
        })
    }

    pub async fn create_bucket(&self, bucket: &str, acl: Option<&str>) -> Result<(), AppError> {
        if !self.provider().capabilities().bucket_acl {
            return Err(AppError::Unsupported(
                "bucket ACL is not supported by this provider".to_string(),
            ));
        }
        let mut headers = BTreeMap::new();
        if let Some(acl) = acl {
            let acl_header = self
                .provider()
                .acl_header()
                .ok_or_else(|| AppError::Unsupported("ACL is not supported".to_string()))?;
            headers.insert(acl_header.to_string(), acl.to_string());
        }
        let client = self.for_bucket(bucket);
        let response = client
            .request("PUT", None, &BTreeMap::new(), headers, None)
            .await?;
        crate::client::ensure_success(&response)
    }

    pub async fn delete_bucket(&self, bucket: &str) -> Result<(), AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("DELETE", None, &BTreeMap::new(), BTreeMap::new(), None)
            .await?;
        if response.status == 409 {
            let code = error_code(&String::from_utf8_lossy(&response.body))
                .unwrap_or_else(|| "BucketNotEmpty".to_string());
            return Err(AppError::Conflict(code));
        }
        crate::client::ensure_success(&response)
    }

    pub fn get_oss_endpoint(&self) -> String {
        crate::endpoint::host(self.endpoint())
    }
}
