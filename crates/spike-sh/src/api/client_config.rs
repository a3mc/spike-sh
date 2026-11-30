//! Client configuration.
//!
//! Owns the timeouts and the retry schedule a client is built with.
//! Depends on `transport::RetryPolicy`.

use std::time::Duration;

use crate::transport::RetryPolicy;

const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 10_000;
const DEFAULT_CONNECT_TIMEOUT_MS: u64 = 3_000;

/// Timeouts and retry schedule of a [`SpikeClient`](super::SpikeClient).
///
/// Defaults: 10 s per attempt, 3 s to connect, and the default
/// [`RetryPolicy`]. Measured API latency is about 1 s per call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    request_timeout: Duration,
    connect_timeout: Duration,
    retry: RetryPolicy,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_millis(DEFAULT_REQUEST_TIMEOUT_MS),
            connect_timeout: Duration::from_millis(DEFAULT_CONNECT_TIMEOUT_MS),
            retry: RetryPolicy::default(),
        }
    }
}

impl ClientConfig {
    /// Sets the time limit of one attempt, from request sent to body received.
    #[must_use]
    pub const fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Sets the time limit for establishing a connection.
    #[must_use]
    pub const fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Sets the retry schedule.
    #[must_use]
    pub const fn with_retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    /// Time limit of one attempt.
    pub const fn request_timeout(&self) -> Duration {
        self.request_timeout
    }

    /// Time limit for establishing a connection.
    pub const fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// Retry schedule.
    pub const fn retry(&self) -> &RetryPolicy {
        &self.retry
    }
}
