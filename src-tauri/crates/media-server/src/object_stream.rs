//! 对象流服务核心：仅对「已注册对象键」签发受控令牌 URL，并复用 `range::parse_range` 提供 Range/206 语义。

use std::collections::HashSet;
use std::sync::Mutex;

use crate::token::PathToken;

pub const STREAM_ROUTE_PREFIX: &str = "/stream";

pub struct ObjectStream {
    token: PathToken,
    allowed: Mutex<HashSet<String>>,
}

impl ObjectStream {
    pub fn new(token: PathToken) -> Self {
        Self {
            token,
            allowed: Mutex::new(HashSet::new()),
        }
    }

    /// 注册允许流式访问的对象键（目录/键白名单）。
    pub fn register(&self, key: &str) {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            self.allowed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(trimmed.to_string());
        }
    }

    pub fn is_registered(&self, key: &str) -> bool {
        self.allowed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains(key)
    }

    /// 仅为已注册对象签发受控路径；未注册返回 None。
    pub fn issue_path(&self, key: &str) -> Option<String> {
        if !self.is_registered(key) {
            return None;
        }
        Some(format!(
            "{STREAM_ROUTE_PREFIX}/{key}?token={}",
            self.token.issue(key)
        ))
    }

    /// 访问校验：必须已注册且令牌对应该键。
    pub fn verify(&self, key: &str, token: &str) -> bool {
        self.is_registered(key) && self.token.verify(key, token)
    }
}
