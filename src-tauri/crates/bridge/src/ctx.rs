use osb_core::{AppError, PathGuard};
use serde::{Deserialize, Serialize};
use serde_json::Value;

fn default_connect_timeout() -> i64 {
    60_000
}

fn default_provider() -> String {
    "aliyun_oss".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountCtx {
    #[serde(rename = "accessKeyId")]
    pub access_key_id: String,
    #[serde(rename = "accessKeySecret")]
    pub access_key_secret: String,
    #[serde(
        rename = "securityToken",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub security_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(
        rename = "customDomain",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub custom_domain: Option<String>,
    #[serde(
        rename = "privateLink",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub private_link: Option<String>,
    #[serde(rename = "requestPayer", default)]
    pub request_payer: bool,
    #[serde(rename = "connectTimeout", default = "default_connect_timeout")]
    pub connect_timeout: i64,
    #[serde(
        rename = "listObjectNum",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub list_object_num: Option<i64>,
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default)]
    pub accelerate: bool,
}

impl AccountCtx {
    pub fn from_value(value: &Value) -> Result<Self, AppError> {
        let mut ctx: AccountCtx = serde_json::from_value(value.clone())
            .map_err(|err| AppError::InvalidArg(format!("account ctx: {err}")))?;
        if let Some(legacy) = value.get("requestpaystatus").and_then(Value::as_str) {
            ctx.request_payer = legacy.eq_ignore_ascii_case("YES");
        }
        ctx.validate()?;
        Ok(ctx)
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if self.access_key_id.trim().is_empty() {
            return Err(AppError::InvalidArg("accessKeyId must not be empty".into()));
        }
        if self.access_key_secret.trim().is_empty() {
            return Err(AppError::InvalidArg(
                "accessKeySecret must not be empty".into(),
            ));
        }
        if self.connect_timeout <= 0 {
            return Err(AppError::InvalidArg(
                "connectTimeout must be positive".into(),
            ));
        }
        if let Some(limit) = self.list_object_num {
            if !(1..=1000).contains(&limit) {
                return Err(AppError::InvalidArg(
                    "listObjectNum must be within 1..=1000".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn guard_for(&self, roots: impl IntoIterator<Item = std::path::PathBuf>) -> PathGuard {
        PathGuard::new(roots)
    }

    pub fn bucket_endpoint(&self, bucket: &str, default_endpoint: &str) -> String {
        if let Some(domain) = &self.custom_domain {
            if self.provider != "aliyun_oss" {
                return format!("https://{domain}/{bucket}");
            }
            return format!("https://{bucket}.{domain}");
        }
        if let Some(endpoint) = &self.endpoint {
            return endpoint.clone();
        }
        default_endpoint.to_string()
    }
}
