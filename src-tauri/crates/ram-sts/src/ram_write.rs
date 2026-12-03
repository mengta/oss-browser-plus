//! RAM 写方法：复用 `ram_read::call` 的 RPC V1 签名；删除类由前端确认（后端仅执行动作）。

use std::collections::BTreeMap;

use osb_core::AppError;
use oss::http::HttpClient;
use serde_json::Value;

use crate::ram_read::{call, RamRequest};
use crate::sts::StsCredentials;

fn params(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

pub async fn create_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    display_name: Option<&str>,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = params(&[("UserName", user_name)]);
    if let Some(display) = display_name.filter(|value| !value.trim().is_empty()) {
        extra.insert("DisplayName".to_string(), display.to_string());
    }
    call(
        client,
        &RamRequest {
            credentials,
            action: "CreateUser",
            extra,
            endpoint,
        },
    )
    .await
}

pub async fn update_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    new_user_name: Option<&str>,
    display_name: Option<&str>,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = params(&[("UserName", user_name)]);
    if let Some(value) = new_user_name.filter(|value| !value.trim().is_empty()) {
        extra.insert("NewUserName".to_string(), value.to_string());
    }
    if let Some(value) = display_name.filter(|value| !value.trim().is_empty()) {
        extra.insert("NewDisplayName".to_string(), value.to_string());
    }
    call(
        client,
        &RamRequest {
            credentials,
            action: "UpdateUser",
            extra,
            endpoint,
        },
    )
    .await
}

pub async fn delete_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "DeleteUser",
            extra: params(&[("UserName", user_name)]),
            endpoint,
        },
    )
    .await
}

pub async fn create_access_key(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "CreateAccessKey",
            extra: params(&[("UserName", user_name)]),
            endpoint,
        },
    )
    .await
}

pub async fn update_access_key(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    access_key_id: &str,
    status: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "UpdateAccessKey",
            extra: params(&[
                ("UserName", user_name),
                ("UserAccessKeyId", access_key_id),
                ("Status", status),
            ]),
            endpoint,
        },
    )
    .await
}

pub async fn delete_access_key(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    access_key_id: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "DeleteAccessKey",
            extra: params(&[("UserName", user_name), ("UserAccessKeyId", access_key_id)]),
            endpoint,
        },
    )
    .await
}

pub async fn attach_policy_to_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    policy_name: &str,
    policy_type: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "AttachPolicyToUser",
            extra: params(&[
                ("UserName", user_name),
                ("PolicyName", policy_name),
                ("PolicyType", policy_type),
            ]),
            endpoint,
        },
    )
    .await
}

pub async fn attach_policy_to_role(
    client: &HttpClient,
    credentials: &StsCredentials,
    role_name: &str,
    policy_name: &str,
    policy_type: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "AttachPolicyToRole",
            extra: params(&[
                ("RoleName", role_name),
                ("PolicyName", policy_name),
                ("PolicyType", policy_type),
            ]),
            endpoint,
        },
    )
    .await
}

pub async fn attach_policy_to_group(
    client: &HttpClient,
    credentials: &StsCredentials,
    group_name: &str,
    policy_name: &str,
    policy_type: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "AttachPolicyToGroup",
            extra: params(&[
                ("GroupName", group_name),
                ("PolicyName", policy_name),
                ("PolicyType", policy_type),
            ]),
            endpoint,
        },
    )
    .await
}

pub async fn detach_policy_from_user(
    client: &HttpClient,
    credentials: &StsCredentials,
    user_name: &str,
    policy_name: &str,
    policy_type: &str,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    call(
        client,
        &RamRequest {
            credentials,
            action: "DetachPolicyFromUser",
            extra: params(&[
                ("UserName", user_name),
                ("PolicyName", policy_name),
                ("PolicyType", policy_type),
            ]),
            endpoint,
        },
    )
    .await
}

pub async fn create_policy(
    client: &HttpClient,
    credentials: &StsCredentials,
    policy_name: &str,
    policy_document: &str,
    description: Option<&str>,
    endpoint: Option<&str>,
) -> Result<Value, AppError> {
    let mut extra = params(&[
        ("PolicyName", policy_name),
        ("PolicyDocument", policy_document),
    ]);
    if let Some(value) = description.filter(|value| !value.trim().is_empty()) {
        extra.insert("Description".to_string(), value.to_string());
    }
    call(
        client,
        &RamRequest {
            credentials,
            action: "CreatePolicy",
            extra,
            endpoint,
        },
    )
    .await
}
