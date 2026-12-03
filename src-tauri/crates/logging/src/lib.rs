//! 日志与诊断：分级、滚动、脱敏、渲染错误限流与事件码常量（RT B0-017）。
pub mod ratelimit;
pub mod redact;
pub mod rolling;

use std::path::Path;
use std::sync::{Arc, Mutex};

pub use ratelimit::{LimitPolicy, RateLimiter};
pub use redact::redact;
pub use rolling::{rotate_if_needed, RollingPolicy};

pub const EVENT_APP_START: &str = "app.start";
pub const EVENT_APP_LOGIN: &str = "app.login";
pub const EVENT_APP_MIGRATION: &str = "app.migration";
pub const EVENT_APP_UPGRADE: &str = "app.upgrade";
pub const EVENT_APP_TRANSFER_ERROR: &str = "app.transfer.error";
pub const EVENT_APP_IPC_ERROR: &str = "app.ipc.error";
pub const EVENT_SINGLE_INSTANCE_FOCUS: &str = "single_instance.focus";
pub const EVENT_WINDOW_CREATED: &str = "window.created";

pub const EVENTS: [&str; 8] = [
    EVENT_APP_START,
    EVENT_APP_LOGIN,
    EVENT_APP_MIGRATION,
    EVENT_APP_UPGRADE,
    EVENT_APP_TRANSFER_ERROR,
    EVENT_APP_IPC_ERROR,
    EVENT_SINGLE_INSTANCE_FOCUS,
    EVENT_WINDOW_CREATED,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Off,
    Error,
    Info,
    Verbose,
}

pub fn parse_level(raw: &str) -> LogLevel {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "none" | "silent" => LogLevel::Off,
        "error" => LogLevel::Error,
        "verbose" | "debug" | "trace" => LogLevel::Verbose,
        _ => LogLevel::Info,
    }
}

pub fn to_tracing_level(level: LogLevel) -> Option<tracing::Level> {
    match level {
        LogLevel::Off => None,
        LogLevel::Error => Some(tracing::Level::ERROR),
        LogLevel::Info => Some(tracing::Level::INFO),
        LogLevel::Verbose => Some(tracing::Level::TRACE),
    }
}

pub struct Logger {
    level: LogLevel,
    limiter: Mutex<RateLimiter>,
}

impl Logger {
    pub fn new(level: LogLevel) -> Self {
        Self {
            level,
            limiter: Mutex::new(RateLimiter::new(LimitPolicy::default())),
        }
    }

    pub fn level(&self) -> LogLevel {
        self.level
    }

    pub fn allow_renderer_error(&self, fingerprint: &str) -> bool {
        let mut limiter = match self.limiter.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        limiter.allow(fingerprint, std::time::Instant::now())
    }
}

pub fn init(level: LogLevel, log_path: &Path) -> std::io::Result<()> {
    rolling::rotate_if_needed(log_path, RollingPolicy::default())?;
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    let writer = Arc::new(Mutex::new(file));

    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || SharedWriter(writer.clone()));
    if let Some(max_level) = to_tracing_level(level) {
        subscriber.with_max_level(max_level).init();
    }
    Ok(())
}

struct SharedWriter(Arc<Mutex<std::fs::File>>);

impl std::io::Write for SharedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut file = match self.0.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        file.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let mut file = match self.0.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        file.flush()
    }
}
