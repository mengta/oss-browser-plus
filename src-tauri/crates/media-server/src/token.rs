use std::time::{SystemTime, UNIX_EPOCH};

pub const TOKEN_QUERY: &str = "token";

fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 返回 path 的目录部分（用于目录级 token，使 HTML 与其同目录子资源共享令牌）。
pub fn directory_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(index) => &path[..index],
        None => "",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathToken {
    secret: String,
}

impl PathToken {
    pub fn new(secret: impl Into<String>) -> Self {
        Self {
            secret: secret.into(),
        }
    }

    pub fn generate() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let stack = (&nanos as *const u128) as u128;
        Self::new(format!(
            "{:032x}",
            nanos ^ (u128::from(std::process::id()) << 64) ^ stack
        ))
    }

    pub fn secret(&self) -> &str {
        self.secret.as_str()
    }

    pub fn issue(&self, path: &str) -> String {
        format!("{:016x}", fnv1a(&(self.secret.clone() + "|" + path)))
    }

    pub fn verify(&self, path: &str, token: &str) -> bool {
        if token.is_empty() {
            return false;
        }
        token == self.issue(path) || token == self.issue(directory_of(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_of_extracts_parent() {
        assert_eq!(directory_of("flv.js"), "");
        assert_eq!(directory_of("sub/flv.js"), "sub");
        assert_eq!(directory_of("a/b/c.js"), "a/b");
    }

    #[test]
    fn verify_accepts_exact_and_directory_scope() {
        let token = PathToken::new("secret");
        let exact = token.issue("flv.js");
        assert!(token.verify("flv.js", &exact));
        // 目录级 token（root 目录）对同目录兄弟 flv-player.html 有效
        let dir = token.issue(directory_of("flv-player.html"));
        assert!(token.verify("flv.js", &dir));
        assert!(!token.verify("flv.js", ""));
        assert!(!token.verify("flv.js", "wrong"));
    }
}
