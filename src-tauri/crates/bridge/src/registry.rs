use osb_core::AppError;

use crate::generated::{CommandSpec, TimeoutClass, COMMANDS};

pub fn find(domain: &str, method: &str) -> Option<&'static CommandSpec> {
    COMMANDS
        .iter()
        .find(|spec| spec.domain == domain && spec.method == method)
}

pub fn by_command(command: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|spec| spec.command == command)
}

pub fn require(domain: &str, method: &str) -> Result<&'static CommandSpec, AppError> {
    find(domain, method)
        .ok_or_else(|| AppError::Unavailable(format!("{domain}.{method} is not registered")))
}

pub fn timeout_class(domain: &str, method: &str) -> TimeoutClass {
    find(domain, method)
        .map(|spec| spec.timeout)
        .unwrap_or(TimeoutClass::Default)
}

pub fn count() -> usize {
    COMMANDS.len()
}

pub fn domains() -> Vec<&'static str> {
    crate::generated::DOMAINS.to_vec()
}
