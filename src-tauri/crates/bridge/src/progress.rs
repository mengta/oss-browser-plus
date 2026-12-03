use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

/// 一次性进度流：命令返回时关闭，关闭后不再产生任何 payload。
#[derive(Debug)]
pub struct ProgressStream {
    id: String,
    active: AtomicBool,
}

impl ProgressStream {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            active: AtomicBool::new(true),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn close(&self) {
        self.active.store(false, Ordering::SeqCst);
    }

    /// 生成 `{progressId, progress:{current,total,errorCount}}`；流已关闭时返回 `None`。
    pub fn payload(&self, current: u64, total: u64, error_count: u64) -> Option<Value> {
        if !self.is_active() {
            return None;
        }
        Some(json!({
            "progressId": self.id,
            "progress": {
                "current": current,
                "total": total,
                "errorCount": error_count,
            }
        }))
    }
}

#[derive(Debug, Default)]
pub struct ProgressRegistry {
    streams: Mutex<HashMap<String, Arc<ProgressStream>>>,
}

impl ProgressRegistry {
    pub fn start(&self, id: impl Into<String>) -> Arc<ProgressStream> {
        let stream = Arc::new(ProgressStream::new(id));
        self.lock()
            .insert(stream.id().to_string(), Arc::clone(&stream));
        stream
    }

    pub fn close(&self, stream: &Arc<ProgressStream>) {
        stream.close();
        let mut streams = self.lock();
        if streams
            .get(stream.id())
            .map(|registered| Arc::ptr_eq(registered, stream))
            .unwrap_or(false)
        {
            streams.remove(stream.id());
        }
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.lock()
            .get(id)
            .map(|stream| stream.is_active())
            .unwrap_or(false)
    }

    pub fn active_count(&self) -> usize {
        self.lock().len()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<ProgressStream>>> {
        self.streams
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
