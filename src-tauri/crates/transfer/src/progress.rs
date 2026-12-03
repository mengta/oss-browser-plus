use std::collections::VecDeque;

pub const MERGE_WINDOW_MS: u64 = 16;
pub const SPEED_WINDOW_MS: u64 = 1000;

#[derive(Debug, Default)]
pub struct SpeedWindow {
    samples: VecDeque<(u64, u64)>,
}

impl SpeedWindow {
    pub fn push(&mut self, now_ms: u64, loaded: u64) {
        self.samples.push_back((now_ms, loaded));
        self.prune(now_ms);
    }

    fn prune(&mut self, now_ms: u64) {
        while let Some(&(timestamp, _)) = self.samples.front() {
            if now_ms.saturating_sub(timestamp) > SPEED_WINDOW_MS {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn speed(&self) -> u64 {
        if self.samples.len() < 2 {
            return 0;
        }
        let first = self.samples.front().unwrap();
        let last = self.samples.back().unwrap();
        let elapsed = last.0.saturating_sub(first.0);
        if elapsed == 0 {
            return 0;
        }
        let delta = last.1.saturating_sub(first.1);
        ((delta as u128 * 1000) / elapsed as u128) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    pub speed: u64,
    pub emit: bool,
}

#[derive(Debug)]
pub struct ProgressAggregator {
    window: SpeedWindow,
    last_emit: Option<u64>,
}

impl Default for ProgressAggregator {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressAggregator {
    pub fn new() -> Self {
        Self {
            window: SpeedWindow::default(),
            last_emit: None,
        }
    }

    pub fn tick(&mut self, now_ms: u64, loaded: u64) -> Tick {
        self.window.push(now_ms, loaded);
        let speed = self.window.speed();
        let emit = match self.last_emit {
            Some(last) => now_ms.saturating_sub(last) >= MERGE_WINDOW_MS,
            None => true,
        };
        if emit {
            self.last_emit = Some(now_ms);
        }
        Tick { speed, emit }
    }
}
