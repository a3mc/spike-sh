//! Classification of a failed attempt.
//!
//! Owns the rule that decides, from how far an attempt got, which error the
//! caller sees and whether another attempt is allowed. A write that may have
//! reached the API is not repeated. Performs no I/O and does not sleep.
//! Depends on `domain`.

use crate::domain::{Error, HttpMethod};

/// How far an attempt got before it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Nothing reached the server: the request was not built or the connection was not set up.
    NotSent,
    /// The request was written, or may have been; no status arrived.
    Sent,
    /// A status other than 2xx arrived.
    Status(u16),
    /// A 2xx status arrived; reading the body failed.
    Body(u16),
}

/// One failed attempt: the error and the stage it happened in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptFailure {
    error: Error,
    stage: Stage,
}

impl AttemptFailure {
    pub const fn new(error: Error, stage: Stage) -> Self {
        Self { error, stage }
    }

    /// The error to report for a request sent with `method`, and whether
    /// another attempt is allowed.
    ///
    /// A read may be repeated after any retryable error. A write may be
    /// repeated only when it did not reach the server or was refused with
    /// HTTP 429. A write that failed after it was sent, without a status
    /// that rules out processing, is reported as `Error::ResponseLost`.
    pub fn settle(self, method: HttpMethod) -> (Error, bool) {
        match method {
            HttpMethod::Get => (self.error, true),
            HttpMethod::Post => settle_write(self.error, self.stage),
        }
    }
}

fn settle_write(error: Error, stage: Stage) -> (Error, bool) {
    match (stage, error) {
        (Stage::NotSent, error) | (Stage::Status(_), error @ Error::RateLimited { .. }) => {
            (error, true)
        }
        (Stage::Sent, Error::Timeout | Error::Connection) => {
            (Error::ResponseLost { status: None }, false)
        }
        // A 5xx can come from a gateway after the API processed the request.
        (Stage::Status(status), Error::Server { .. })
        | (Stage::Body(status), Error::Timeout | Error::Connection) => (
            Error::ResponseLost {
                status: Some(status),
            },
            false,
        ),
        (_, error) => (error, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(error: Error, stage: Stage) -> (Error, bool) {
        AttemptFailure::new(error, stage).settle(HttpMethod::Post)
    }

    #[test]
    fn reads_keep_the_error_and_may_be_repeated() {
        for stage in [Stage::NotSent, Stage::Sent, Stage::Body(200)] {
            let settled = AttemptFailure::new(Error::Timeout, stage).settle(HttpMethod::Get);
            assert_eq!(settled, (Error::Timeout, true));
        }
    }

    #[test]
    fn write_is_repeated_only_when_not_sent_or_rate_limited() {
        assert_eq!(
            write(Error::Connection, Stage::NotSent),
            (Error::Connection, true)
        );
        assert_eq!(
            write(Error::Timeout, Stage::NotSent),
            (Error::Timeout, true)
        );
        let limited = Error::RateLimited { retry_after: None };
        assert_eq!(write(limited.clone(), Stage::Status(429)), (limited, true));
    }

    #[test]
    fn write_with_unknown_outcome_is_response_lost() {
        assert_eq!(
            write(Error::Connection, Stage::Sent),
            (Error::ResponseLost { status: None }, false)
        );
        assert_eq!(
            write(Error::Timeout, Stage::Body(201)),
            (Error::ResponseLost { status: Some(201) }, false)
        );
        assert_eq!(
            write(Error::Server { status: 502 }, Stage::Status(502)),
            (Error::ResponseLost { status: Some(502) }, false)
        );
    }

    #[test]
    fn write_refused_by_status_keeps_its_error_and_is_not_repeated() {
        // HTTP 408: the server did not receive the whole request.
        assert_eq!(
            write(Error::Timeout, Stage::Status(408)),
            (Error::Timeout, false)
        );
        assert_eq!(
            write(Error::Rejected { status: 422 }, Stage::Status(422)),
            (Error::Rejected { status: 422 }, false)
        );
        let too_large = Error::ResponseTooLarge { max_bytes: 1 };
        assert_eq!(
            write(too_large.clone(), Stage::Body(200)),
            (too_large, false)
        );
    }
}
