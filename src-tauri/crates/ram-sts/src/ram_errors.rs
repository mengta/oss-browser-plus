//! RAM 错误映射：无权限（NoPermission/Forbidden.RAM 等）映射为 `NO_PERMISSION` 且不重试。

use osb_core::AppError;

pub const NO_PERMISSION_CODES: [&str; 4] = [
    "NoPermission",
    "NoPermission.RAM",
    "Forbidden",
    "Forbidden.RAM",
];

pub fn is_no_permission(code: &str) -> bool {
    NO_PERMISSION_CODES
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(code))
}

/// 无权限错误不重试；其余（幂等）可重试。
pub fn should_retry(code: &str) -> bool {
    !is_no_permission(code)
}

pub fn map_error(code: &str, message: &str) -> AppError {
    if is_no_permission(code) {
        AppError::NoPermission(message.to_string())
    } else {
        AppError::Internal(format!("{code}: {message}"))
    }
}
