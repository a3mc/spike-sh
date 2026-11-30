//! Network adapter: HTTPS exchange with the API, timeouts, and bounded retries.
//!
//! Holds no incident logic and logs neither credentials nor bodies.
//! Depends on `domain`.

mod attempt_failure;
mod http_transport;
mod retry_policy;

pub use http_transport::HttpTransport;
pub use retry_policy::RetryPolicy;
