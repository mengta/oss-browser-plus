use thiserror::Error;

pub const UNAVAILABLE: &str = "UNAVAILABLE";
pub const INVALID_ARG: &str = "INVALID_ARG";
pub const INTERNAL: &str = "INTERNAL";
pub const TIMEOUT: &str = "TIMEOUT";
pub const NOT_FOUND: &str = "NOT_FOUND";
pub const IO: &str = "IO";
pub const NETWORK: &str = "NETWORK";
pub const CHECKSUM: &str = "CHECKSUM";
pub const PARTIAL_FAILURE: &str = "PARTIAL_FAILURE";
pub const BAD_VERSION: &str = "BAD_VERSION";
pub const BAD_PATH: &str = "BAD_PATH";
pub const PACKAGE_MISSING: &str = "PACKAGE_MISSING";
pub const SMTP_ERROR: &str = "SMTP_ERROR";
pub const INVALID_ACCESS_KEY_ID: &str = "InvalidAccessKeyId";
pub const CONFLICT: &str = "CONFLICT";
pub const LIMIT_EXCEEDED: &str = "LIMIT_EXCEEDED";
pub const NO_PERMISSION: &str = "NO_PERMISSION";
pub const UNSUPPORTED: &str = "UNSUPPORTED";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AppError {
    #[error("capability unavailable: {0}")]
    Unavailable(String),
    #[error("invalid argument: {0}")]
    InvalidArg(String),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("timeout: {0}")]
    Timeout(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("io error: {0}")]
    Io(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("checksum mismatch: {0}")]
    Checksum(String),
    #[error("partial failure: {0}")]
    PartialFailure(String),
    #[error("bad version: {0}")]
    BadVersion(String),
    #[error("bad path: {0}")]
    BadPath(String),
    #[error("package missing: {0}")]
    PackageMissing(String),
    #[error("smtp error: {0}")]
    Smtp(String),
    #[error("invalid access key id: {0}")]
    InvalidAccessKeyId(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("limit exceeded: {0}")]
    LimitExceeded(String),
    #[error("no permission: {0}")]
    NoPermission(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Unavailable(_) => UNAVAILABLE,
            AppError::InvalidArg(_) => INVALID_ARG,
            AppError::Internal(_) => INTERNAL,
            AppError::Timeout(_) => TIMEOUT,
            AppError::NotFound(_) => NOT_FOUND,
            AppError::Io(_) => IO,
            AppError::Network(_) => NETWORK,
            AppError::Checksum(_) => CHECKSUM,
            AppError::PartialFailure(_) => PARTIAL_FAILURE,
            AppError::BadVersion(_) => BAD_VERSION,
            AppError::BadPath(_) => BAD_PATH,
            AppError::PackageMissing(_) => PACKAGE_MISSING,
            AppError::Smtp(_) => SMTP_ERROR,
            AppError::InvalidAccessKeyId(_) => INVALID_ACCESS_KEY_ID,
            AppError::Conflict(_) => CONFLICT,
            AppError::LimitExceeded(_) => LIMIT_EXCEEDED,
            AppError::NoPermission(_) => NO_PERMISSION,
            AppError::Unsupported(_) => UNSUPPORTED,
        }
    }

    pub fn message(&self) -> String {
        self.to_string()
    }
}
