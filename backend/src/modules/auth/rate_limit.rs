use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::shared::{AppError, AppResult};

const MAX_TRACKED_KEYS: usize = 10_000;

/// In-process sliding-window rate limiter for authentication endpoints.
/// Avoids external Redis dependencies while enforcing per-IP and per-account limits.
#[derive(Debug)]
pub struct AuthRateLimiter {
    max_attempts: u32,
    window: Duration,
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl AuthRateLimiter {
    pub fn new(max_attempts: u32, window_secs: u64) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            window: Duration::from_secs(window_secs.max(1)),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Reject if `key` has already reached or exceeded the sliding-window threshold.
    pub fn check_limit(&self, key: &str) -> AppResult<()> {
        let now = Instant::now();
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(entries) = map.get_mut(key) {
            prune_old(entries, now, self.window);
            if entries.len() >= self.max_attempts as usize {
                return Err(AppError::too_many_requests(
                    "Too many attempts. Please wait a few minutes before trying again.",
                ));
            }
            if entries.is_empty() {
                map.remove(key);
            }
        }

        Ok(())
    }

    /// Record an attempt (e.g., failed login or verification request) and reject if exceeded.
    pub fn check_and_record(&self, key: &str) -> AppResult<()> {
        let now = Instant::now();
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if map.len() >= MAX_TRACKED_KEYS {
            evict_expired(&mut map, now, self.window);
        }

        let entries = map.entry(key.to_string()).or_default();
        prune_old(entries, now, self.window);
        if entries.len() >= self.max_attempts as usize {
            return Err(AppError::too_many_requests(
                "Too many attempts. Please wait a few minutes before trying again.",
            ));
        }

        entries.push_back(now);
        Ok(())
    }

    /// Record a failed attempt without returning an error (used after checking credentials).
    pub fn record_failure(&self, key: &str) {
        let now = Instant::now();
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if map.len() >= MAX_TRACKED_KEYS {
            evict_expired(&mut map, now, self.window);
        }

        let entries = map.entry(key.to_string()).or_default();
        prune_old(entries, now, self.window);
        entries.push_back(now);
    }

    /// Reset tracked failures for `key` (e.g., after a successful login).
    pub fn clear(&self, key: &str) {
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.remove(key);
    }
}

fn prune_old(entries: &mut VecDeque<Instant>, now: Instant, window: Duration) {
    while let Some(&front) = entries.front() {
        if now.duration_since(front) >= window {
            entries.pop_front();
        } else {
            break;
        }
    }
}

fn evict_expired(map: &mut HashMap<String, VecDeque<Instant>>, now: Instant, window: Duration) {
    map.retain(|_, entries| {
        prune_old(entries, now, window);
        !entries.is_empty()
    });
}
