use sha2::{Digest, Sha256};
use storage::progress::PROGRESS_PREFIXES;
use storage::{atomic_write_string, ProgressStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrateStatus {
    Migrated,
    AlreadyHashed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrateOutcome {
    pub from: String,
    pub to: String,
    pub status: MigrateStatus,
}

pub fn legacy_name(prefix: &str, ak: &str) -> String {
    format!("{prefix}{ak}.json")
}

pub fn hashed_name(prefix: &str, ak: &str) -> String {
    let token = if is_hashed_ak(ak) {
        ak.to_string()
    } else {
        sha256_hex(ak)[..16].to_string()
    };
    format!("{prefix}{token}.json")
}

fn is_hashed_ak(ak: &str) -> bool {
    ak.len() == 16 && ak.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// 旧明文进度名 → `sha256(AK)` 前 16 位；新名写成功后才删旧名，失败保留旧文件。
pub fn migrate_progress(store: &ProgressStore, ak: &str) -> Vec<MigrateOutcome> {
    let mut outcomes = Vec::new();
    for prefix in PROGRESS_PREFIXES {
        let from = legacy_name(prefix, ak);
        let to = hashed_name(prefix, ak);
        let Ok(read) = store.read(&from) else {
            continue;
        };
        if !read.exists {
            continue;
        }
        if from == to {
            outcomes.push(MigrateOutcome {
                from,
                to,
                status: MigrateStatus::AlreadyHashed,
            });
            continue;
        }

        let target_exists = store.read(&to).map(|target| target.exists).unwrap_or(false);
        if target_exists {
            let removed = std::fs::remove_file(store.root().join(&from)).is_ok();
            outcomes.push(MigrateOutcome {
                from,
                to,
                status: if removed {
                    MigrateStatus::Migrated
                } else {
                    MigrateStatus::Failed
                },
            });
            continue;
        }

        if atomic_write_string(&store.root().join(&to), &read.content).is_err() {
            outcomes.push(MigrateOutcome {
                from,
                to,
                status: MigrateStatus::Failed,
            });
            continue;
        }
        let _ = std::fs::remove_file(store.root().join(&from));
        outcomes.push(MigrateOutcome {
            from,
            to,
            status: MigrateStatus::Migrated,
        });
    }
    outcomes
}

fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}
