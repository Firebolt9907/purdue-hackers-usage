use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

/// In-memory token buckets keyed by caller (an IP address or a token digest).
pub struct RateLimiter {
    capacity: f64,
    per_second: f64,
    buckets: Mutex<HashMap<String, Bucket>>,
}

struct Bucket {
    tokens: f64,
    at: Instant,
}

/// Above this many tracked keys, buckets that have refilled completely are dropped.
const PRUNE_ABOVE: usize = 10_000;

impl RateLimiter {
    /// Allows bursts of `capacity` and a sustained `per_minute` rate.
    pub fn new(capacity: u32, per_minute: u32) -> RateLimiter {
        RateLimiter {
            capacity: capacity as f64,
            per_second: per_minute as f64 / 60.0,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn check(&self, key: &str) -> bool {
        self.check_at(key, Instant::now())
    }

    fn check_at(&self, key: &str, now: Instant) -> bool {
        let mut buckets = self.buckets.lock().unwrap_or_else(|p| p.into_inner());
        if buckets.len() > PRUNE_ABOVE {
            let full_after = self.capacity / self.per_second;
            buckets.retain(|_, b| now.duration_since(b.at).as_secs_f64() < full_after);
        }
        let bucket = buckets.entry(key.to_string()).or_insert(Bucket {
            tokens: self.capacity,
            at: now,
        });
        let elapsed = now.saturating_duration_since(bucket.at).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * self.per_second).min(self.capacity);
        bucket.at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn bucket_allows_burst_then_refills_per_key() {
        let rl = RateLimiter::new(3, 60);
        let t0 = Instant::now();
        assert!((0..3).all(|_| rl.check_at("a", t0)));
        assert!(!rl.check_at("a", t0));
        assert!(rl.check_at("b", t0), "keys are independent");
        assert!(
            rl.check_at("a", t0 + Duration::from_secs(1)),
            "one token per second at 60/min"
        );
        assert!(!rl.check_at("a", t0 + Duration::from_secs(1)));
    }
}
