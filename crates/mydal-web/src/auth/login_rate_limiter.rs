use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DEFAULT_MAX_ATTEMPTS: usize = 10;
const DEFAULT_WINDOW: Duration = Duration::from_secs(60);
const MAX_TRACKED_KEYS: usize = 1_024;

/// Sliding-window rate limiter for failed login attempts.
#[derive(Debug)]
pub struct LoginRateLimiter {
    max_attempts: usize,
    window: Duration,
    attempts: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl LoginRateLimiter {
    /// Creates a rate limiter with the default policy (10 failed attempts per
    /// 60-second sliding window per client key).
    #[must_use]
    pub fn new() -> Self {
        Self::with_limits(DEFAULT_MAX_ATTEMPTS, DEFAULT_WINDOW)
    }

    /// Creates a rate limiter with explicit attempt and window bounds.
    #[must_use]
    pub fn with_limits(max_attempts: usize, window: Duration) -> Self {
        Self {
            max_attempts,
            window,
            attempts: Mutex::new(HashMap::new()),
        }
    }

    /// Returns `true` if `key` is allowed to attempt login at `now`.
    #[must_use]
    pub fn is_allowed(&self, key: &str, now: Instant) -> bool {
        let Ok(mut guard) = self.attempts.lock() else {
            return true;
        };
        let Some(queue) = guard.get_mut(key) else {
            return true;
        };
        prune_queue(queue, self.window, now);
        let allowed = queue.len() < self.max_attempts;
        if queue.is_empty() {
            guard.remove(key);
        }
        allowed
    }

    /// Records a failed login attempt for `key` at `now`.
    pub fn record_failure(&self, key: &str, now: Instant) {
        let Ok(mut guard) = self.attempts.lock() else {
            return;
        };

        if guard.len() >= MAX_TRACKED_KEYS && !guard.contains_key(key) {
            guard.retain(|_, queue| {
                prune_queue(queue, self.window, now);
                !queue.is_empty()
            });
            if guard.len() >= MAX_TRACKED_KEYS {
                guard.clear();
            }
        }

        let queue = guard.entry(key.to_owned()).or_default();
        prune_queue(queue, self.window, now);
        queue.push_back(now);
    }

    /// Clears recorded failures for `key` after a successful login.
    pub fn record_success(&self, key: &str) {
        if let Ok(mut guard) = self.attempts.lock() {
            guard.remove(key);
        }
    }
}

impl Default for LoginRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

fn prune_queue(queue: &mut VecDeque<Instant>, window: Duration, now: Instant) {
    while let Some(&front) = queue.front() {
        if now.saturating_duration_since(front) >= window {
            queue.pop_front();
        } else {
            break;
        }
    }
}
