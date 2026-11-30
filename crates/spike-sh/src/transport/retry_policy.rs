//! Retry schedule for failed requests.
//!
//! Owns the decision whether a failed attempt is repeated and after what
//! delay. Performs no I/O and does not sleep. Depends on `domain::Error`.

use std::time::Duration;

use crate::domain::Error;

const DEFAULT_MAX_ATTEMPTS: u32 = 4;
const DEFAULT_BASE_DELAY_MS: u64 = 250;
const DEFAULT_MAX_DELAY_MS: u64 = 5_000;

/// Bounded exponential backoff with jitter.
///
/// The delay ceiling before attempt `n + 1` is `base_delay * 2^(n - 1)`,
/// capped at `max_delay`. The delay used is between half the ceiling and the
/// ceiling. A `Retry-After` value from the server replaces the computed
/// delay and is capped at `max_delay` as well.
///
/// Reads are repeated after any retryable error. Writes (trigger,
/// acknowledge, resolve) are repeated only after a connect failure or
/// HTTP 429, when the API cannot have processed them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    max_attempts: u32,
    base_delay: Duration,
    max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self::new(
            DEFAULT_MAX_ATTEMPTS,
            Duration::from_millis(DEFAULT_BASE_DELAY_MS),
            Duration::from_millis(DEFAULT_MAX_DELAY_MS),
        )
    }
}

impl RetryPolicy {
    /// A policy of at most `max_attempts` attempts in total; zero is treated as one.
    pub const fn new(max_attempts: u32, base_delay: Duration, max_delay: Duration) -> Self {
        Self {
            max_attempts: if max_attempts == 0 { 1 } else { max_attempts },
            base_delay,
            max_delay,
        }
    }

    /// A policy that makes one attempt and never retries.
    pub const fn single_attempt() -> Self {
        Self::new(1, Duration::ZERO, Duration::ZERO)
    }

    /// Total number of attempts, the first one included.
    pub const fn max_attempts(&self) -> u32 {
        self.max_attempts
    }

    /// Delay before the next attempt, or `None` when `error` ends the request.
    ///
    /// `attempt` is the number of the attempt that failed, starting at 1.
    pub(crate) fn delay_before_retry(&self, attempt: u32, error: &Error) -> Option<Duration> {
        if attempt >= self.max_attempts || !error.is_retryable() {
            return None;
        }
        if let Error::RateLimited {
            retry_after: Some(server_delay),
        } = error
        {
            return Some((*server_delay).min(self.max_delay));
        }
        let ceiling_ms = duration_ms(self.backoff_ceiling(attempt));
        let floor_ms = ceiling_ms / 2;
        Some(Duration::from_millis(fastrand::u64(floor_ms..=ceiling_ms)))
    }

    fn backoff_ceiling(&self, attempt: u32) -> Duration {
        let factor = 1_u64
            .checked_shl(attempt.saturating_sub(1))
            .unwrap_or(u64::MAX);
        let ceiling_ms = duration_ms(self.base_delay).saturating_mul(factor);
        Duration::from_millis(ceiling_ms).min(self.max_delay)
    }
}

fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> RetryPolicy {
        RetryPolicy::new(4, Duration::from_millis(100), Duration::from_millis(350))
    }

    #[test]
    fn ceiling_doubles_and_is_capped() {
        let policy = policy();
        assert_eq!(policy.backoff_ceiling(1), Duration::from_millis(100));
        assert_eq!(policy.backoff_ceiling(2), Duration::from_millis(200));
        assert_eq!(policy.backoff_ceiling(3), Duration::from_millis(350));
        assert_eq!(policy.backoff_ceiling(200), Duration::from_millis(350));
    }

    #[test]
    fn delay_stays_between_half_the_ceiling_and_the_ceiling() {
        let policy = policy();
        for _ in 0..200 {
            let delay = policy.delay_before_retry(2, &Error::Timeout).unwrap();
            assert!(delay >= Duration::from_millis(100) && delay <= Duration::from_millis(200));
        }
    }

    #[test]
    fn stops_at_the_attempt_limit_and_on_permanent_errors() {
        let policy = policy();
        assert!(policy.delay_before_retry(3, &Error::Timeout).is_some());
        assert_eq!(policy.delay_before_retry(4, &Error::Timeout), None);
        assert_eq!(policy.delay_before_retry(1, &Error::Unauthorized), None);
        assert_eq!(policy.delay_before_retry(1, &Error::NoChange), None);
        assert_eq!(
            RetryPolicy::single_attempt().delay_before_retry(1, &Error::Timeout),
            None
        );
        assert_eq!(
            RetryPolicy::new(0, Duration::ZERO, Duration::ZERO).max_attempts(),
            1
        );
    }

    #[test]
    fn server_supplied_delay_is_used_and_capped() {
        let policy = policy();
        let short = Error::RateLimited {
            retry_after: Some(Duration::from_millis(120)),
        };
        let long = Error::RateLimited {
            retry_after: Some(Duration::from_secs(3_600)),
        };
        assert_eq!(
            policy.delay_before_retry(1, &short),
            Some(Duration::from_millis(120))
        );
        assert_eq!(
            policy.delay_before_retry(1, &long),
            Some(Duration::from_millis(350))
        );
    }
}
