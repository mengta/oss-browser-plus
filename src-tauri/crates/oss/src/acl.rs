use std::collections::BTreeMap;

use osb_core::AppError;

use crate::client::OssClient;

pub const ACL_HEADER: &str = "x-oss-acl";
pub const DEFAULT_ACL: &str = "default";
pub const VALID_ACLS: [&str; 3] = ["private", "public-read", "public-read-write"];

fn validate_acl(acl: &str) -> Result<(), AppError> {
    if VALID_ACLS.contains(&acl.trim()) {
        return Ok(());
    }
    Err(AppError::InvalidArg(format!(
        "acl must be one of {}",
        VALID_ACLS.join("/")
    )))
}

fn acl_subresource() -> BTreeMap<String, String> {
    let mut query = BTreeMap::new();
    query.insert("acl".to_string(), String::new());
    query
}

pub fn parse_acl(xml: &str) -> String {
    if let Some(start) = xml.find("<Grant>") {
        let rest = &xml[start + "<Grant>".len()..];
        if let Some(end) = rest.find("</Grant>") {
            let value = rest[..end].trim();
            if !value.is_empty() {
                return value.to_string();
            }
        }
    }
    DEFAULT_ACL.to_string()
}

impl OssClient {
    pub async fn get_bucket_acl(&self, bucket: &str) -> Result<String, AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("GET", None, &acl_subresource(), BTreeMap::new(), None)
            .await?;
        crate::client::ensure_success(&response)?;
        Ok(parse_acl(&String::from_utf8_lossy(&response.body)))
    }

    pub async fn update_bucket_acl(&self, bucket: &str, acl: &str) -> Result<(), AppError> {
        validate_acl(acl)?;
        if !self.provider().capabilities().bucket_acl {
            return Err(AppError::Unsupported(
                "bucket ACL is not supported by this provider".to_string(),
            ));
        }
        let acl_header = self
            .provider()
            .acl_header()
            .ok_or_else(|| AppError::Unsupported("ACL is not supported".to_string()))?;
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        headers.insert(acl_header.to_string(), acl.to_string());
        let response = client
            .request("PUT", None, &acl_subresource(), headers, Some(Vec::new()))
            .await?;
        crate::client::ensure_success(&response)
    }

    pub async fn get_object_acl(&self, bucket: &str, key: &str) -> Result<String, AppError> {
        let client = self.for_bucket(bucket);
        let response = client
            .request("GET", Some(key), &acl_subresource(), BTreeMap::new(), None)
            .await?;
        crate::client::ensure_success(&response)?;
        Ok(parse_acl(&String::from_utf8_lossy(&response.body)))
    }

    pub async fn update_object_acl(
        &self,
        bucket: &str,
        key: &str,
        acl: &str,
    ) -> Result<(), AppError> {
        validate_acl(acl)?;
        if !self.provider().capabilities().object_acl {
            return Err(AppError::Unsupported(
                "object ACL is not supported by this provider".to_string(),
            ));
        }
        let acl_header = self
            .provider()
            .acl_header()
            .ok_or_else(|| AppError::Unsupported("ACL is not supported".to_string()))?;
        let client = self.for_bucket(bucket);
        let mut headers = BTreeMap::new();
        headers.insert(acl_header.to_string(), acl.to_string());
        let response = client
            .request(
                "PUT",
                Some(key),
                &acl_subresource(),
                headers,
                Some(Vec::new()),
            )
            .await?;
        crate::client::ensure_success(&response)
    }
}
