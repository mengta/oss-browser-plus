use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const WINDOW: Duration = Duration::from_secs(60);
pub const MAX_EVENTS: usize = 20;
pub const DEDUPE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitPolicy {
    pub window: Duration,
    pub max: usize,
    pub dedupe: Duration,
}

impl Default for LimitPolicy {
    fn default() -> Self {
        Self {
            window: WINDOW,
            max: MAX_EVENTS,
            dedupe: DEDUPE,
        }
    }
}

#[derive(Debug)]
pub struct RateLimiter {
    policy: LimitPolicy,
    window_start: Option<Instant>,
    count: usize,
    last_seen: HashMap<String, Instant>,
}

impl RateLimiter {
    pub fn new(policy: LimitPolicy) -> Self {
        Self {
            policy,
            window_start: None,
            count: 0,
            last_seen: HashMap::new(),
        }
    }

    pub fn policy(&self) -> LimitPolicy {
        self.policy
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn allow(&mut self, fingerprint: &str, now: Instant) -> bool {
        if let Some(last) = self.last_seen.get(fingerprint) {
            if now.duration_since(*last) < self.policy.dedupe {
                return false;
            }
        }

        let start = *self.window_start.get_or_insert(now);
        if now.duration_since(start) >= self.policy.window {
            self.window_start = Some(now);
            self.count = 0;
        }
        if self.count >= self.policy.max {
            return false;
        }

        self.count += 1;
        self.last_seen.insert(fingerprint.to_string(), now);
        self.last_seen
            .retain(|_, seen| now.duration_since(*seen) < self.policy.dedupe);
        true
    }
}
