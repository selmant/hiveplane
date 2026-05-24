use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_FAILURES_BEFORE_BACKOFF: u32 = 5;
const BACKOFF_BASE_DELAY: Duration = Duration::from_secs(1);
const BACKOFF_MAX_DELAY: Duration = Duration::from_secs(30);
const ENTRY_TTL: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Default)]
pub struct LoginThrottle {
    attempts: Mutex<HashMap<String, AttemptState>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginThrottleDecision {
    Allow,
    Backoff(Duration),
}

#[derive(Debug, Clone)]
struct AttemptState {
    consecutive_failures: u32,
    blocked_until: Option<Instant>,
    last_seen: Instant,
}

impl LoginThrottle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check(&self, key: &str) -> LoginThrottleDecision {
        let now = Instant::now();
        let mut attempts = self.attempts.lock().expect("login throttle mutex poisoned");
        prune_stale(&mut attempts, now);

        let Some(state) = attempts.get_mut(key) else {
            return LoginThrottleDecision::Allow;
        };

        state.last_seen = now;
        match state.blocked_until {
            Some(blocked_until) if blocked_until > now => {
                LoginThrottleDecision::Backoff(blocked_until.duration_since(now))
            }
            _ => {
                state.blocked_until = None;
                LoginThrottleDecision::Allow
            }
        }
    }

    pub fn record_failure(&self, key: &str) -> LoginThrottleDecision {
        let now = Instant::now();
        let mut attempts = self.attempts.lock().expect("login throttle mutex poisoned");
        prune_stale(&mut attempts, now);

        let state = attempts
            .entry(key.to_string())
            .or_insert_with(|| AttemptState {
                consecutive_failures: 0,
                blocked_until: None,
                last_seen: now,
            });

        state.last_seen = now;
        state.consecutive_failures = state.consecutive_failures.saturating_add(1);

        if state.consecutive_failures < MAX_FAILURES_BEFORE_BACKOFF {
            state.blocked_until = None;
            return LoginThrottleDecision::Allow;
        }

        let delay = backoff_delay(state.consecutive_failures);
        state.blocked_until = Some(now + delay);
        LoginThrottleDecision::Backoff(delay)
    }

    pub fn record_success(&self, key: &str) {
        let mut attempts = self.attempts.lock().expect("login throttle mutex poisoned");
        attempts.remove(key);
    }
}

fn prune_stale(attempts: &mut HashMap<String, AttemptState>, now: Instant) {
    attempts.retain(|_, state| now.duration_since(state.last_seen) <= ENTRY_TTL);
}

fn backoff_delay(consecutive_failures: u32) -> Duration {
    let exponent = consecutive_failures.saturating_sub(MAX_FAILURES_BEFORE_BACKOFF);
    let multiplier = 1u32.checked_shl(exponent).unwrap_or(u32::MAX);
    BACKOFF_BASE_DELAY
        .saturating_mul(multiplier)
        .min(BACKOFF_MAX_DELAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_backing_off_after_threshold() {
        let throttle = LoginThrottle::new();

        for _ in 0..4 {
            assert_eq!(
                throttle.record_failure("owner@example.com"),
                LoginThrottleDecision::Allow
            );
        }

        match throttle.record_failure("owner@example.com") {
            LoginThrottleDecision::Backoff(delay) => assert_eq!(delay, Duration::from_secs(1)),
            LoginThrottleDecision::Allow => panic!("expected backoff"),
        }
    }

    #[test]
    fn success_clears_failure_state() {
        let throttle = LoginThrottle::new();

        for _ in 0..5 {
            let _ = throttle.record_failure("owner@example.com");
        }
        throttle.record_success("owner@example.com");

        assert_eq!(
            throttle.check("owner@example.com"),
            LoginThrottleDecision::Allow
        );
        assert_eq!(
            throttle.record_failure("owner@example.com"),
            LoginThrottleDecision::Allow
        );
    }
}
