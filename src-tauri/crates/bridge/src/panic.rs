use std::panic::{catch_unwind, AssertUnwindSafe};

use osb_core::AppError;

pub fn catch<T, F>(run: F) -> Result<T, AppError>
where
    F: FnOnce() -> T,
{
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(value) => Ok(value),
        Err(payload) => Err(AppError::Internal(format!(
            "panic: {}",
            describe(payload.as_ref())
        ))),
    }
}

fn describe(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    "unknown panic payload".to_string()
}
