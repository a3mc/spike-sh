//! Transport double for tests of the lifecycle area.
//!
//! Returns one fixed reply and records every request it receives.
//! Depends on `domain`.

use std::future::{self, Future};
use std::sync::{Mutex, PoisonError};

use crate::domain::{ApiRequest, Error, ResponseBody, Transport};

type Reply = Result<ResponseBody, Error>;

/// Answers the first request with its reply and later ones with `Error::Connection`.
pub struct RecordedTransport {
    reply: Mutex<Option<Reply>>,
    requests: Mutex<Vec<ApiRequest>>,
}

impl RecordedTransport {
    /// A transport that answers once with `body`.
    pub fn replying(body: &str) -> Self {
        Self::with_reply(Ok(body.as_bytes().to_vec().into()))
    }

    /// A transport that answers once with `error`.
    pub fn failing(error: Error) -> Self {
        Self::with_reply(Err(error))
    }

    fn with_reply(reply: Reply) -> Self {
        Self {
            reply: Mutex::new(Some(reply)),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// The single request received; panics when the count differs from one.
    pub fn only_request(&self) -> ApiRequest {
        let requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(requests.len(), 1, "expected exactly one request");
        requests[0].clone()
    }
}

impl Transport for RecordedTransport {
    fn send(&self, request: ApiRequest) -> impl Future<Output = Reply> + Send {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        let reply = self
            .reply
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or(Err(Error::Connection));
        future::ready(reply)
    }
}
