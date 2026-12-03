//! Retry policy — Phase 1 slice 1.1 (plan §2.4).
//!
//! Narrow and observable: initial request + at most 4 retries,
//! jittered exponential backoff, for rate-limit / provider-internal /
//! unsent-or-unknown-delivery failures ONLY. Everything else fails
//! fast on the first attempt. The retry count and every attempt are
//! observable (the caller logs each attempt; the loop records the
//! retry count in the ledger).

use std::time::Duration;

use crate::llm::types::LlmError;

/// Maximum retries after the initial request (plan §2.4).
pub const MAX_RETRIES: u32 = 4;
/// Base backoff in milliseconds (doubles per attempt, plus jitter).
pub const BASE_BACKOFF_MS: u64 = 500;
/// Backoff never exceeds this, however many attempts.
pub const MAX_BACKOFF_MS: u64 = 30_000;

/// Jittered exponential backoff for `attempt` (0 = first retry).
/// `delay = min(base * 2^attempt, max) + jitter`, where jitter is a
/// deterministic pseudo-random value in `[0, base)` derived from
/// `seed` (so tests can assert the bounds without sleeping, and
/// production passes a time-derived seed so concurrent loops do not
/// retry in lockstep).
pub fn backoff_delay_ms(attempt: u32, base_ms: u64, seed: u64) -> u64 {
    let exp = base_ms.saturating_mul(1u64 << attempt.min(6));
    let capped = exp.min(MAX_BACKOFF_MS);
    // xorshift64 — no `rand` dependency for one jitter value.
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    let jitter = x % base_ms.max(1);
    capped.saturating_add(jitter).min(MAX_BACKOFF_MS + base_ms)
}

/// Time-derived seed for production jitter (nanoseconds since epoch).
pub fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678)
}

/// How many attempts a call may make in total (initial + retries).
pub fn max_attempts(max_retries: u32) -> u32 {
    max_retries.min(MAX_RETRIES) + 1
}

/// Decide whether `error` may be retried at `attempt` (0-based,
/// counting the initial request as attempt 0). Returns the backoff to
/// sleep before the next attempt, or `None` when the call must fail.
pub fn next_retry(error: &LlmError, attempt: u32, max_retries: u32) -> Option<Duration> {
    if !error.is_retryable() {
        return None;
    }
    if attempt >= max_retries.min(MAX_RETRIES) {
        return None;
    }
    Some(Duration::from_millis(backoff_delay_ms(
        attempt,
        BASE_BACKOFF_MS,
        time_seed(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_is_capped() {
        let d0 = backoff_delay_ms(0, 500, 1);
        let d1 = backoff_delay_ms(1, 500, 1);
        let d4 = backoff_delay_ms(4, 500, 1);
        assert!((500..1000).contains(&d0), "d0={d0}");
        assert!((1000..1500).contains(&d1), "d1={d1}");
        assert!((8000..=30_500).contains(&d4), "d4={d4}");
        assert!(backoff_delay_ms(10, 500, 1) <= 30_500);
    }

    #[test]
    fn backoff_jitter_varies_with_seed() {
        let a = backoff_delay_ms(0, 500, 1);
        let b = backoff_delay_ms(0, 500, 2);
        // Jitter is a value in [0, base); two seeds need not differ,
        // but across a spread of seeds the values must vary.
        let values: Vec<u64> = (0..20).map(|s| backoff_delay_ms(0, 500, s)).collect();
        assert!(values.iter().min() != values.iter().max());
        let _ = (a, b);
    }

    #[test]
    fn only_retryable_errors_retry() {
        let retryable = LlmError::Retryable("429".into());
        let unknown = LlmError::UnknownDelivery("timeout".into());
        let permanent = LlmError::Permanent("400".into());
        let missing = LlmError::KeyMissing("DEFTER_API_KEY".into());
        assert!(next_retry(&retryable, 0, 4).is_some());
        assert!(next_retry(&unknown, 0, 4).is_some());
        assert!(next_retry(&permanent, 0, 4).is_none());
        assert!(next_retry(&missing, 0, 4).is_none());
    }

    #[test]
    fn retries_stop_after_four() {
        let e = LlmError::Retryable("429".into());
        // attempt 0..3 may retry (4 retries total); attempt 4 must not.
        for attempt in 0..4 {
            assert!(next_retry(&e, attempt, 4).is_some(), "attempt {attempt}");
        }
        assert!(next_retry(&e, 4, 4).is_none());
        assert_eq!(max_attempts(4), 5);
        assert_eq!(max_attempts(99), 5);
    }
}
