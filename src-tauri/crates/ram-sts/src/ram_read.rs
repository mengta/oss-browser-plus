//! RAM 读方法：RPC V1 签名复用 `signer`，返回 JSON；错误经 `ram_errors` 映射（无权限→NO_PERMISSION）。

use std::collections::BTreeMap;

use osb_core::AppError;
use oss::http::{HttpClient, OssRequest};
use serde_json::Value;

use crate::ram_errors::map_error;
use crate::signer::{canonicalized_query, sign_params, SIGNATURE_METHOD, SIGNATURE_VERSION};
use crate::sts::{iso8601_now, signature_nonce, StsCredentials};

pub const DEFAULT_ENDPOINT: &str = "ram.aliyuncs.com";
pub const API_VERSION: &str = "2015-05-01";

pub fn endpoint_url(endpoint: Option<&str>) -> String {
    match endpoint.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) if value.starts_with("http://") || value.starts_with("https://") => {
            value.trim_end_matches('/').to_string()
        }
        Some(value) => format!("https://{}", value.trim_end_matches('/')),
        None => format!("https://{DEFAULT_ENDPOINT}"),
    }
}

pub struct RamRequest<'a> {
    pub credentials: &'a StsCredentials,
    pub action: &'a str,
    pub extra: BTreeMap<String, String>,
    pub endpoint: Option<&'a str>,
}

pub async fn call(client: &HttpClient, request: &RamRequest<'_>) -> Result<Value, AppError> {
    let mut params = BTreeMap::new();
    params.insert("Action".to_string(), request.action.to_string());
    params.insert("Format".to_string(), "JSON".to_string());
    params.insert("Version".to_string(), API_VERSION.to_string());
    params.insert(
        "AccessKeyId".to_string(),
        request.credentials.access_key_id.clone(),
    );
    params.insert("SignatureMethod".to_string(), SIGNATURE_METHOD.to_string());
    params.insert(
        "SignatureVersion".to_string(),
        SIGNATURE_VERSION.to_string(),
    );
    params.insert("SignatureNonce".to_string(), signature_nonce());
    params.insert("Timestamp".to_string(), iso8601_now());
    for (key, value) in &request.extra {
        params.insert(key.clone(), value.clone());
    }
    if let Some(token) = request
        .credentials
        .security_token
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        params.insert("SecurityToken".to_string(), token.to_string());
    }

    sign_params(&mut params, &request.credentials.access_key_secret, "GET");
    let query = canonicalized_query(&params);
    let url = format!("{}?{query}", endpoint_url(request.endpoint));

    let response = client.send(OssRequest::new("GET", url)).await?;
    let parsed: Value = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
    if !(200..=299).contains(&response.status) {
        let code = parsed
            .get("Code")
            .and_then(Value::as_str)
            .unwrap_or("Error");
        let message = parsed
            .get("Message")
            .and_then(Value::as_str)
            .unwrap_or("ram request failed");
        return Err(map_error(code, message));
    }
    Ok(parsed)
}

fn empty() -> BTreeMap<String, String> {
    BTreeMap::new()
}

pub async fn list_users(
    client: &HttpClient,
    credentials: &StsCredentials,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "ListUsers",
            extra: empty(),
            endpoint,
        },
    )
    .await
}

/// ListUsers 分页：传入 Marker/MaxItems（分页参数生效）。
pub async fn list_users_page(
    client: &HttpClient,
    credentials: &StsCredentials,
    marker: Option<&str>,
    max_items: Option<u32>,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = empty();
    if let Some(marker) = marker.filter(|value| !value.is_empty()) {
        extra.insert("Marker".to_string(), marker.to_string());
    }
    if let Some(max_items) = max_items {
        extra.insert("MaxItems".to_string(), max_items.to_string());
    }
    call(
        client,
        &RamRequest {
            credentials,
            action: "ListUsers",
            extra,
            endpoint,
        },
    )
    .await
}

pub async fn list_groups(
    client: &HttpClient,
    credentials: &StsCredentials,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "ListGroups",
            extra: empty(),
            endpoint,
        },
    )
    .await
}

pub async fn list_roles(
    client: &HttpClient,
    credentials: &StsCredentials,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "ListRoles",
            extra: empty(),
            endpoint,
        },
    )
    .await
}

pub async fn list_policies_for_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = empty();
    extra.insert("UserName".to_string(), user_name.to_string());
    call(
        client,
        &RamRequest {
            credentials,
            action: "ListPoliciesForUser",
            extra,
            endpoint,
        },
    )
    .await
}

pub async fn get_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = empty();
    extra.insert("UserName".to_string(), user_name.to_string());
    call(
        client,
        &RamRequest {
            credentials,
            action: "GetUser",
            extra,
            endpoint,
        },
    )
    .await
}

pub async fn get_policy(
    client: &HttpClient,
    credentials: &StsCredentials,
    policy_name: &str,
    policy_type: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = empty();
    extra.insert("PolicyName".to_string(), policy_name.to_string());
    extra.insert("PolicyType".to_string(), policy_type.to_string());
    call(
        client,
        &RamRequest {
            credentials,
            action: "GetPolicy",
            extra,
            endpoint,
        },
    )
    .await
}

pub async fn list_access_keys(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = empty();
    extra.insert("UserName".to_string(), user_name.to_string());
    call(
        client,
        &RamRequest {
            credentials,
            action: "ListAccessKeys",
            extra,
            endpoint,
        },
    )
    .await
}
