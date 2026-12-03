use std::time::Duration;

use crate::generated::TimeoutClass;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(8);
pub const DIALOG_TIMEOUT: Duration = Duration::from_secs(60);
pub const MAIL_TIMEOUT: Duration = Duration::from_secs(20);

pub fn duration_for(class: TimeoutClass) -> Option<Duration> {
    match class {
        TimeoutClass::None => None,
        TimeoutClass::Dialog => Some(DIALOG_TIMEOUT),
        TimeoutClass::Mail => Some(MAIL_TIMEOUT),
        TimeoutClass::Default => Some(DEFAULT_TIMEOUT),
    }
}

pub fn class_name(class: TimeoutClass) -> &'static str {
    match class {
        TimeoutClass::None => "none",
        TimeoutClass::Dialog => "dialog",
        TimeoutClass::Mail => "mail",
        TimeoutClass::Default => "default",
    }
}
