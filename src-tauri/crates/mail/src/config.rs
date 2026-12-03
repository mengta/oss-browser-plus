//! 邮件配置：字段级校验、损坏回退，以及 Debug 输出对密码脱敏。

use std::fmt;

use osb_core::AppError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DEFAULT_PORT: u16 = 465;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailConfig {
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub secure: bool,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
}

fn default_port() -> u16 {
    DEFAULT_PORT
}

impl Default for MailConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: DEFAULT_PORT,
            secure: true,
            user: String::new(),
            password: String::new(),
            from: String::new(),
            to: String::new(),
        }
    }
}

fn redacted_debug(cfg: &MailConfig) -> String {
    format!(
        "MailConfig {{ host: {:?}, port: {}, secure: {}, user: {:?}, password: \"***\", from: {:?}, to: {:?} }}",
        cfg.host, cfg.port, cfg.secure, cfg.user, cfg.from, cfg.to
    )
}

/// 字段级校验：host 必填、port ∈ 1..=65535、secure 必须为布尔。
pub fn validate(value: &Value) -> Result<(), AppError> {
    let host = value
        .get("host")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if host.is_empty() {
        return Err(AppError::InvalidArg("host is required".to_string()));
    }
    if let Some(port) = value.get("port") {
        let port = port
            .as_u64()
            .ok_or_else(|| AppError::InvalidArg("port must be an integer".to_string()))?;
        if !(1..=65535).contains(&port) {
            return Err(AppError::InvalidArg(
                "port must be between 1 and 65535".to_string(),
            ));
        }
    }
    if let Some(secure) = value.get("secure") {
        if !secure.is_boolean() {
            return Err(AppError::InvalidArg("secure must be a boolean".to_string()));
        }
    }
    Ok(())
}

pub fn is_valid_raw(raw: &str) -> bool {
    serde_json::from_str::<MailConfig>(raw).is_ok()
}

/// 读取配置：损坏（含非法/缺失）回退默认（port=465），调用方据 `is_valid_raw` 保留原始文本。
pub fn load(raw: &str) -> MailConfig {
    match serde_json::from_str::<MailConfig>(raw) {
        Ok(mut cfg) => {
            if cfg.port == 0 {
                cfg.port = DEFAULT_PORT;
            }
            cfg
        }
        Err(_) => MailConfig::default(),
    }
}

/// 脱敏 Debug：确保日志不含密码。
impl fmt::Display for MailConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&redacted_debug(self))
    }
}

/// 重写 Debug 使密码恒为 `***`。
pub fn debug_redacted(cfg: &MailConfig) -> String {
    redacted_debug(cfg)
}
