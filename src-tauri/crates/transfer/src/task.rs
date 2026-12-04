use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use osb_core::AppError;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskType {
    Upload,
    Download,
}

impl TaskType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskType::Upload => "upload",
            TaskType::Download => "download",
        }
    }

    pub fn prefix(&self) -> &'static str {
        match self {
            TaskType::Upload => "up",
            TaskType::Download => "down",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Waiting,
    Started,
    Paused,
    Failed,
    Finished,
    Canceled,
}

impl TaskStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskStatus::Waiting => "waiting",
            TaskStatus::Started => "started",
            TaskStatus::Paused => "paused",
            TaskStatus::Failed => "failed",
            TaskStatus::Finished => "finished",
            TaskStatus::Canceled => "canceled",
        }
    }

    pub fn parse(value: &str) -> Option<TaskStatus> {
        Some(match value {
            "waiting" => TaskStatus::Waiting,
            "started" => TaskStatus::Started,
            "paused" => TaskStatus::Paused,
            "failed" => TaskStatus::Failed,
            "finished" => TaskStatus::Finished,
            "canceled" => TaskStatus::Canceled,
            _ => return None,
        })
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            TaskStatus::Failed | TaskStatus::Finished | TaskStatus::Canceled
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Prog {
    pub loaded: u64,
    pub total: u64,
}

pub fn percent_of(loaded: u64, total: u64) -> u32 {
    loaded
        .saturating_mul(100)
        .checked_add(total / 2)
        .and_then(|value| value.checked_div(total))
        .map(|value| value as u32)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskSnapshot {
    #[serde(rename = "taskId")]
    pub task_id: String,
    #[serde(rename = "type")]
    pub task_type: String,
    pub status: String,
    pub percent: u32,
    pub prog: Prog,
    pub speed: u64,
    pub message: String,
    #[serde(rename = "ecCode")]
    pub ec_code: String,
    #[serde(rename = "requestId")]
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Value>,
    #[serde(rename = "checkPoints", skip_serializing_if = "Option::is_none")]
    pub check_points: Option<Value>,
    #[serde(rename = "crc64Str", skip_serializing_if = "Option::is_none")]
    pub crc64_str: Option<String>,
    #[serde(rename = "hashCrc64ecma", skip_serializing_if = "Option::is_none")]
    pub hash_crc64ecma: Option<String>,
    #[serde(rename = "retryTimes", skip_serializing_if = "Option::is_none")]
    pub retry_times: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub task_id: String,
    pub task_type: TaskType,
    pub status: TaskStatus,
    pub prog: Prog,
    pub speed: u64,
    pub message: String,
    pub ec_code: String,
    pub request_id: String,
    pub from: Option<Value>,
    pub to: Option<Value>,
    pub check_points: Option<Value>,
    pub crc64_str: Option<String>,
    pub hash_crc64ecma: Option<String>,
    pub retry_times: u32,
    pub provider: Option<String>,
    percent_floor: u32,
}

impl Task {
    fn build(&self) -> TaskSnapshot {
        TaskSnapshot {
            task_id: self.task_id.clone(),
            task_type: self.task_type.as_str().to_string(),
            status: self.status.as_str().to_string(),
            percent: self.percent_floor,
            prog: self.prog,
            speed: self.speed,
            message: self.message.clone(),
            ec_code: self.ec_code.clone(),
            request_id: self.request_id.clone(),
            from: self.from.clone(),
            to: self.to.clone(),
            check_points: self.check_points.clone(),
            crc64_str: self.crc64_str.clone(),
            hash_crc64ecma: self.hash_crc64ecma.clone(),
            retry_times: None,
            provider: self.provider.clone(),
        }
    }

    pub fn snapshot(&self) -> TaskSnapshot {
        self.build()
    }

    pub fn snapshot_with_retry(&self, retry_times: u32) -> TaskSnapshot {
        let mut snapshot = self.build();
        snapshot.retry_times = Some(retry_times);
        snapshot
    }

    pub fn update_progress(&mut self, loaded: u64, total: u64) {
        self.prog = Prog { loaded, total };
        let percent = percent_of(loaded, total);
        if percent > self.percent_floor {
            self.percent_floor = percent;
        }
    }

    pub fn reset_progress(&mut self, loaded: u64, total: u64) {
        self.prog = Prog { loaded, total };
        self.percent_floor = percent_of(loaded, total);
    }
}

pub struct Registry {
    inner: Mutex<Inner>,
}

struct Inner {
    tasks: HashMap<String, Task>,
    seq: u64,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                tasks: HashMap::new(),
                seq: 0,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn create(
        &self,
        task_type: TaskType,
        from: Option<Value>,
        to: Option<Value>,
        total: u64,
    ) -> String {
        let mut inner = self.lock();
        inner.seq += 1;
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0);
        let id = format!("{}-{}-{}", task_type.prefix(), epoch, inner.seq);
        let task = Task {
            task_id: id.clone(),
            task_type,
            status: TaskStatus::Waiting,
            prog: Prog { loaded: 0, total },
            speed: 0,
            message: String::new(),
            ec_code: String::new(),
            request_id: String::new(),
            from,
            to,
            check_points: None,
            crc64_str: None,
            hash_crc64ecma: None,
            retry_times: 0,
            provider: None,
            percent_floor: 0,
        };
        inner.tasks.insert(id.clone(), task);
        id
    }

    pub fn get(&self, task_id: &str) -> Option<Task> {
        self.lock().tasks.get(task_id).cloned()
    }

    pub fn task_type(&self, task_id: &str) -> Option<TaskType> {
        self.lock().tasks.get(task_id).map(|task| task.task_type)
    }

    fn with_task<F: FnOnce(&mut Task)>(&self, task_id: &str, f: F) -> Result<(), AppError> {
        let mut inner = self.lock();
        let task = inner
            .tasks
            .get_mut(task_id)
            .ok_or_else(|| AppError::NotFound(format!("task {task_id} not found")))?;
        f(task);
        Ok(())
    }

    pub fn set_status(&self, task_id: &str, status: TaskStatus) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.status = status)
    }

    pub fn update_progress(&self, task_id: &str, loaded: u64, total: u64) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.update_progress(loaded, total))
    }

    pub fn reset_progress(&self, task_id: &str, loaded: u64, total: u64) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.reset_progress(loaded, total))
    }

    pub fn set_speed(&self, task_id: &str, speed: u64) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.speed = speed)
    }

    pub fn set_error(
        &self,
        task_id: &str,
        ec_code: &str,
        request_id: &str,
        message: &str,
    ) -> Result<(), AppError> {
        self.with_task(task_id, |task| {
            task.ec_code = ec_code.to_string();
            task.request_id = request_id.to_string();
            task.message = message.to_string();
        })
    }

    pub fn set_check_points(&self, task_id: &str, check_points: Value) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.check_points = Some(check_points))
    }

    pub fn set_crc(&self, task_id: &str, crc64_str: &str, hash: &str) -> Result<(), AppError> {
        self.with_task(task_id, |task| {
            task.crc64_str = Some(crc64_str.to_string());
            task.hash_crc64ecma = Some(hash.to_string());
        })
    }

    pub fn set_retry(&self, task_id: &str, retry_times: u32) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.retry_times = retry_times)
    }

    pub fn set_provider(&self, task_id: &str, provider: &str) -> Result<(), AppError> {
        self.with_task(task_id, |task| task.provider = Some(provider.to_string()))
    }

    pub fn snapshot_of(&self, task_id: &str) -> Option<TaskSnapshot> {
        self.get(task_id).map(|task| task.snapshot())
    }

    pub fn list(&self) -> Vec<TaskSnapshot> {
        self.lock()
            .tasks
            .values()
            .map(|task| task.snapshot())
            .collect()
    }

    pub fn remove(&self, task_id: &str) -> Result<(), AppError> {
        let mut inner = self.lock();
        inner
            .tasks
            .remove(task_id)
            .map(|_| ())
            .ok_or_else(|| AppError::NotFound(format!("task {task_id} not found")))
    }

    pub fn clear_failed(&self) -> usize {
        let mut inner = self.lock();
        let before = inner.tasks.len();
        inner
            .tasks
            .retain(|_, task| task.status != TaskStatus::Failed);
        before - inner.tasks.len()
    }
}
