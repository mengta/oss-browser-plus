//! 传输任务控制令牌：取消/暂停时置位，执行体在各分片边界检查。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use osb_core::AppError;

pub const CANCELED_MESSAGE: &str = "transfer canceled";

#[derive(Clone, Default, Debug)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn check(&self) -> Result<(), AppError> {
        if self.is_cancelled() {
            Err(AppError::Internal(CANCELED_MESSAGE.to_string()))
        } else {
            Ok(())
        }
    }
}

pub fn is_canceled(error: &AppError) -> bool {
    matches!(error, AppError::Internal(message) if message == CANCELED_MESSAGE)
}
