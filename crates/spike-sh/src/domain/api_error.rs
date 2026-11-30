//! Failure of an API operation.
//!
//! Owns the error type every operation returns. Variants carry status codes,
//! limits, and incident identifiers only: no URL, header, request body, or
//! response body. Depends on `incident_id` and `incident_status`.

use std::time::Duration;

use super::incident_id::IncidentId;
use super::incident_status::IncidentStatus;

/// Why an operation against the Spike.sh API failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No response arrived within the configured timeout.
    ///
    /// On a write, returned only when the connection was not set up in time
    /// or the server answered HTTP 408; a timeout after the request was sent
    /// is [`Error::ResponseLost`].
    #[error("request timed out")]
    Timeout,
    /// The connection could not be established or broke mid-exchange.
    ///
    /// On a write, returned only when the connection was not set up; a break
    /// after the request was sent is [`Error::ResponseLost`].
    #[error("connection to the API failed")]
    Connection,
    /// HTTP 401: the API key is not recognised.
    #[error("API key was rejected (HTTP 401)")]
    Unauthorized,
    /// HTTP 403: the key may not perform this operation.
    #[error("operation is not permitted (HTTP 403)")]
    Forbidden,
    /// HTTP 404, or a success response that carries no record.
    ///
    /// On acknowledge or resolve: the API accepted the request, changed
    /// nothing, and does not know the identifier. No incident was
    /// acknowledged or resolved.
    #[error("not found")]
    NotFound,
    /// HTTP 429.
    #[error("rate limited (HTTP 429)")]
    RateLimited {
        /// Value of the `Retry-After` header, when the server sent one.
        retry_after: Option<Duration>,
    },
    /// HTTP 5xx on a read; a write that receives 5xx is [`Error::ResponseLost`].
    #[error("API server error (HTTP {status})")]
    Server {
        /// Status code received.
        status: u16,
    },
    /// Any other non-success status.
    #[error("request was rejected (HTTP {status})")]
    Rejected {
        /// Status code received.
        status: u16,
    },
    /// HTTP 2xx on a read request, but the body did not have the expected shape.
    ///
    /// Write requests report this case as [`Error::AcceptedUnreadable`].
    #[error("response did not match the expected shape")]
    Decode,
    /// HTTP 2xx on a write request (trigger, acknowledge, resolve), but the
    /// body did not show the outcome in the expected shape.
    ///
    /// The API accepted the request and the write may have been applied: an
    /// incident may be open and paging, or the state change may be in effect.
    /// When `incident` is present, read that incident before repeating the
    /// write. A trigger without it is handled like [`Error::ResponseLost`].
    /// `incident` is the counter-form identifier when it could be read.
    #[error("the API accepted the write, but its response could not be read")]
    AcceptedUnreadable {
        /// Incident the response named, when its identifier was readable.
        incident: Option<IncidentId>,
    },
    /// A write request (trigger, acknowledge, resolve) was sent, but no
    /// response confirmed its outcome; the write may have been applied.
    ///
    /// A write is not retried once it may have reached the API. After an
    /// acknowledge or resolve, read the incident before repeating the write.
    /// After a trigger there is no identifier to read: repeat the trigger
    /// with the same title, see `SpikeClient::trigger`. `status` is the HTTP status when
    /// one arrived: a 2xx means the API accepted the request and the body was
    /// lost; a 5xx came from the API or a gateway in front of it. `None`
    /// means the exchange broke after the request was sent and before any
    /// status arrived.
    #[error("no response confirmed the write; it may have been applied")]
    ResponseLost {
        /// HTTP status received, when one arrived.
        status: Option<u16>,
    },
    /// The response body exceeded the size this client accepts.
    ///
    /// Raised only after an HTTP 2xx status: a write was accepted by the API.
    #[error("response exceeded {max_bytes} bytes")]
    ResponseTooLarge {
        /// Upper bound in bytes.
        max_bytes: usize,
    },
    /// HTTP 2xx on acknowledge or resolve, the response lists no incident as
    /// changed, and a follow-up read found the incident.
    ///
    /// `status` is the state that read returned. The request is complete only
    /// when `status` is the state it asked for, or a later one. An identifier
    /// the API does not know is [`Error::NotFound`], never this variant.
    #[error("the API accepted the request but changed no incident")]
    NoChange {
        /// State of the incident after the request.
        status: IncidentStatus,
    },
    /// Team discovery found a number of teams other than one.
    #[error("the key gives access to {count} teams; select one explicitly")]
    AmbiguousTeam {
        /// Number of teams visible to the key.
        count: usize,
    },
    /// The request body could not be encoded.
    #[error("request could not be encoded")]
    Encode,
    /// The HTTP client could not be constructed.
    #[error("HTTP client could not be constructed")]
    ClientBuild,
    /// The call was polled outside a Tokio 1.x runtime; no request was sent.
    ///
    /// The client needs a Tokio runtime with the IO and time drivers enabled.
    #[error("no Tokio runtime is running")]
    NoRuntime,
}

impl Error {
    /// True when a later attempt of the same request can succeed.
    ///
    /// When a write returns a retryable error, the API did not process it.
    pub const fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::Connection | Self::RateLimited { .. } | Self::Server { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_transient_failures_are_retryable() {
        assert!(Error::Timeout.is_retryable());
        assert!(Error::Connection.is_retryable());
        assert!(Error::RateLimited { retry_after: None }.is_retryable());
        assert!(Error::Server { status: 503 }.is_retryable());
        assert!(!Error::Unauthorized.is_retryable());
        assert!(!Error::NotFound.is_retryable());
        assert!(!Error::Rejected { status: 422 }.is_retryable());
        assert!(
            !Error::NoChange {
                status: IncidentStatus::Resolved
            }
            .is_retryable()
        );
        assert!(!Error::Decode.is_retryable());
        assert!(!Error::AcceptedUnreadable { incident: None }.is_retryable());
        assert!(!Error::ResponseLost { status: None }.is_retryable());
    }
}
