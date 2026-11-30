//! Transport double for tests of the lifecycle area.
//!
//! Returns its fixed replies in order and records every request it receives.
//! Depends on `domain`.

use std::collections::VecDeque;
use std::future::{self, Future};
use std::sync::{Mutex, PoisonError};

use crate::domain::{ApiRequest, Error, ResponseBody, Transport};

type Reply = Result<ResponseBody, Error>;

/// Answers requests with its replies in order and later ones with `Error::Connection`.
pub struct RecordedTransport {
    replies: Mutex<VecDeque<Reply>>,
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

    /// A transport that answers the first request with `reply` and the second with `then`.
    pub fn replying_then(reply: &str, then: Reply) -> Self {
        let transport = Self::replying(reply);
        transport
            .replies
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(then);
        transport
    }

    fn with_reply(reply: Reply) -> Self {
        Self {
            replies: Mutex::new(VecDeque::from([reply])),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// Every request received, in order.
    pub fn requests(&self) -> Vec<ApiRequest> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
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
            .replies
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(Err(Error::Connection));
        future::ready(reply)
    }
}
