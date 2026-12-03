//! 错误详情：`ecCode/requestId/message` 三字段，message 脱敏（不含凭证）。

use serde::Serialize;

pub const MASK: &str = "***";

const SENSITIVE_KEYS: [&str; 5] = [
    "accesskeysecret",
    "accesskeyid",
    "securitytoken",
    "stoken",
    "secret",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorDetail {
    #[serde(rename = "ecCode")]
    pub ec_code: String,
    #[serde(rename = "requestId")]
    pub request_id: String,
    pub message: String,
}

/// 将形如 `AccessKeySecret=xxx`、`securityToken:yyy` 的值替换为 `***`。
pub fn redact(input: &str) -> String {
    input
        .split([' ', '&', ',', ';', '\n', '\t'])
        .map(|word| {
            let lower = word.to_ascii_lowercase();
            for key in SENSITIVE_KEYS {
                if lower.starts_with(key) {
                    if let Some(position) = word.find(['=', ':']) {
                        return format!("{}{}", &word[..=position], MASK);
                    }
                }
            }
            word.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn contains_credentials(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    SENSITIVE_KEYS.iter().any(|key| lower.contains(key))
}

pub fn build(ec_code: &str, request_id: &str, message: &str) -> ErrorDetail {
    ErrorDetail {
        ec_code: ec_code.to_string(),
        request_id: request_id.to_string(),
        message: redact(message),
    }
}
