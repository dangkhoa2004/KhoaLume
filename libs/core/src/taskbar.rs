//! Portable shell retry and recovery policy. No platform handles.
use std::time::{Duration, Instant};

/// Milliseconds before retrying a temporarily busy Explorer.
pub fn retry_delay(attempt: u8) -> u32 {
    (500_u32 << attempt.min(6)).min(30_000)
}

/// Permit up to three worker restarts in a rolling minute.
#[derive(Default)]
pub struct Restarts(Vec<Instant>);

impl Restarts {
    pub fn allow(&mut self, now: Instant) -> bool {
        self.0.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        if self.0.len() >= 3 {
            return false;
        }
        self.0.push(now);
        true
    }
}

#[test]
fn restart_budget_recovers_after_a_minute() {
    let now = Instant::now();
    let mut budget = Restarts::default();
    for _ in 0..3 {
        assert!(budget.allow(now));
    }
    assert!(!budget.allow(now + Duration::from_secs(59)));
    assert!(budget.allow(now + Duration::from_secs(60)));
}
