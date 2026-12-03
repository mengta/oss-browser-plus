use osb_core::AppError;

use crate::task::{TaskStatus, TaskType};

pub fn can_transition(from: TaskStatus, to: TaskStatus) -> bool {
    use TaskStatus::*;
    matches!(
        (from, to),
        (Waiting, Started)
            | (Started, Paused)
            | (Paused, Started)
            | (Started, Failed)
            | (Failed, Started)
            | (Started, Finished)
            | (Started, Canceled)
            | (Paused, Canceled)
    )
}

pub fn apply_transition(from: TaskStatus, to: TaskStatus) -> Result<TaskStatus, AppError> {
    if can_transition(from, to) {
        Ok(to)
    } else {
        Err(AppError::InvalidArg(format!(
            "invalid transition {} -> {}",
            from.as_str(),
            to.as_str()
        )))
    }
}

#[derive(Debug, Clone)]
pub struct ConcurrencyLimiter {
    max_upload: usize,
    max_download: usize,
    running_upload: usize,
    running_download: usize,
}

impl ConcurrencyLimiter {
    pub fn new(max_upload: usize, max_download: usize) -> Self {
        Self {
            max_upload: max_upload.clamp(1, 10),
            max_download: max_download.clamp(1, 10),
            running_upload: 0,
            running_download: 0,
        }
    }

    pub fn can_acquire(&self, task_type: TaskType) -> bool {
        match task_type {
            TaskType::Upload => self.running_upload < self.max_upload,
            TaskType::Download => self.running_download < self.max_download,
        }
    }

    pub fn try_acquire(&mut self, task_type: TaskType) -> bool {
        if !self.can_acquire(task_type) {
            return false;
        }
        match task_type {
            TaskType::Upload => self.running_upload += 1,
            TaskType::Download => self.running_download += 1,
        }
        true
    }

    pub fn release(&mut self, task_type: TaskType) {
        match task_type {
            TaskType::Upload => self.running_upload = self.running_upload.saturating_sub(1),
            TaskType::Download => self.running_download = self.running_download.saturating_sub(1),
        }
    }

    pub fn running(&self, task_type: TaskType) -> usize {
        match task_type {
            TaskType::Upload => self.running_upload,
            TaskType::Download => self.running_download,
        }
    }
}
