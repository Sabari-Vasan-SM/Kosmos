use std::time::Duration;

use rand::Rng;

/// Full-jitter exponential backoff calculator aligned with `docs/05-communication-protocol.md`.
///
/// Formula: `delay_ms = random(0, min(max_ms, base_ms * 2^min(attempt, 8)))`
#[derive(Debug, Clone, Copy)]
pub struct ExponentialBackoff {
    pub base_ms: u64,
    pub max_ms: u64,
}

impl Default for ExponentialBackoff {
    fn default() -> Self {
        Self {
            base_ms: 500,
            max_ms: 60_000,
        }
    }
}

impl ExponentialBackoff {
    pub fn new(base_ms: u64, max_ms: u64) -> Self {
        Self { base_ms, max_ms }
    }

    /// Compute the upper bound (without jitter) for `attempt`.
    pub fn max_delay_for_attempt(&self, attempt: u32) -> Duration {
        let exp = attempt.min(8);
        let raw = self.base_ms.saturating_mul(1u64 << exp);
        Duration::from_millis(raw.min(self.max_ms))
    }

    /// Sample a randomized delay in `[0, max_delay_for_attempt(attempt)]`.
    pub fn next_delay(&self, attempt: u32) -> Duration {
        let cap_ms = self.max_delay_for_attempt(attempt).as_millis() as u64;
        if cap_ms == 0 {
            return Duration::ZERO;
        }
        let jittered = rand::thread_rng().gen_range(0..=cap_ms);
        Duration::from_millis(jittered)
    }
}
