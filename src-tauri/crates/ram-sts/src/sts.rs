use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use osb_core::AppError;
use oss::http::{HttpClient, HttpConfig, OssRequest};
use serde_json::Value;

use crate::signer::{sign_params, SIGNATURE_METHOD, SIGNATURE_VERSION};

pub const DEFAULT_ENDPOINT: &str = "sts.aliyuncs.com";
pub const API_VERSION: &str = "2015-04-01";
pub const DEFAULT_DURATION_SECONDS: u32 = 3600;
pub const MIN_DURATION_SECONDS: u32 = 900;
pub const MAX_DURATION_SECONDS: u32 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StsCredentials {
    pub access_key_id: String,
    pub access_key_secret: String,
    pub security_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StsError {
    pub code: String,
    pub message: String,
    pub request_id: Option<String>,
    pub status_code: u16,
}

impl StsError {
    pub fn transport(message: impl Into<String>) -> Self {
        Self {
            code: "Error".to_string(),
            message: message.into(),
            request_id: None,
            status_code: 0,
        }
    }

    pub fn from_response(status: u16, body: &[u8]) -> Self {
        let parsed: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        let code = parsed
            .get("Code")
            .and_then(Value::as_str)
            .unwrap_or("Error")
            .to_string();
        let message = parsed
            .get("Message")
            .and_then(Value::as_str)
            .unwrap_or("sts request failed")
            .to_string();
        let request_id = parsed
            .get("RequestId")
            .and_then(Value::as_str)
            .map(str::to_string);
        Self {
            code,
            message,
            request_id,
            status_code: status,
        }
    }
}

pub struct AssumeRoleRequest<'a> {
    pub credentials: &'a StsCredentials,
    pub role_arn: &'a str,
    pub policy: Option<&'a str>,
    pub duration_seconds: Option<u32>,
    pub endpoint: Option<&'a str>,
    pub signature_nonce: &'a str,
    pub timestamp: &'a str,
    pub session_name: &'a str,
}

pub async fn assume_role(
    client: &HttpClient,
    request: &AssumeRoleRequest<'_>,
) -> Result<Value, StsError> {
    if request.role_arn.trim().is_empty() {
        return Err(StsError {
            code: "INVALID_ARG".to_string(),
            message: "roleArn is required".to_string(),
            request_id: None,
            status_code: 0,
        });
    }
    let duration = match request.duration_seconds {
        Some(value) if !(MIN_DURATION_SECONDS..=MAX_DURATION_SECONDS).contains(&value) => {
            return Err(StsError {
                code: "INVALID_ARG".to_string(),
                message: format!(
                    "seconds must be between {MIN_DURATION_SECONDS} and {MAX_DURATION_SECONDS}"
                ),
                request_id: None,
                status_code: 0,
            })
        }
        Some(value) => value,
        None => DEFAULT_DURATION_SECONDS,
    };

    let mut params = BTreeMap::new();
    params.insert("Action".to_string(), "AssumeRole".to_string());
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
    params.insert(
        "SignatureNonce".to_string(),
        request.signature_nonce.to_string(),
    );
    params.insert("Timestamp".to_string(), request.timestamp.to_string());
    params.insert("RoleArn".to_string(), request.role_arn.to_string());
    params.insert(
        "RoleSessionName".to_string(),
        request.session_name.to_string(),
    );
    params.insert("DurationSeconds".to_string(), duration.to_string());
    if let Some(policy) = request.policy.filter(|value| !value.trim().is_empty()) {
        params.insert("Policy".to_string(), policy.to_string());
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
    let query = crate::signer::canonicalized_query(&params);
    let url = format!("{}?{query}", endpoint_url(request.endpoint));

    let response = client
        .send(OssRequest::new("GET", url))
        .await
        .map_err(|error| match error {
            AppError::Network(message) | AppError::Io(message) => StsError {
                code: "Error".to_string(),
                message,
                request_id: None,
                status_code: 0,
            },
            other => StsError {
                code: other.code().to_string(),
                message: other.message(),
                request_id: None,
                status_code: 0,
            },
        })?;

    if !(200..=299).contains(&response.status) {
        return Err(StsError::from_response(response.status, &response.body));
    }
    serde_json::from_slice(&response.body).map_err(|error| StsError {
        code: "Error".to_string(),
        message: error.to_string(),
        request_id: None,
        status_code: response.status,
    })
}

pub fn endpoint_url(endpoint: Option<&str>) -> String {
    match endpoint.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) if value.starts_with("http://") || value.starts_with("https://") => {
            value.trim_end_matches('/').to_string()
        }
        Some(value) => format!("https://{}", value.trim_end_matches('/')),
        None => format!("https://{DEFAULT_ENDPOINT}"),
    }
}

pub fn signature_nonce() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::getrandom(&mut bytes).is_err() {
        return format!("{:032x}", 0u128);
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn iso8601_now() -> String {
    iso8601(SystemTime::now())
}

pub fn iso8601(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let remainder = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        remainder / 3600,
        (remainder % 3600) / 60,
        remainder % 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

pub fn default_http_config() -> HttpConfig {
    HttpConfig {
        retry_times: 0,
        ..HttpConfig::default()
    }
}
