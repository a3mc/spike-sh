//! Boundary between the service area and the network.
//!
//! Owns the trait the service area calls and the adapter implements.
//! Depends on `api_request` and `api_error`.

use std::future::Future;

use zeroize::Zeroizing;

use super::api_error::Error;
use super::api_request::ApiRequest;

/// Response body; it can hold integration tokens and is wiped on drop.
pub type ResponseBody = Zeroizing<Vec<u8>>;

/// Performs one API request, including any retries, and returns the body.
pub trait Transport: Send + Sync {
    /// Sends `request` and returns the response body of an HTTP 2xx reply.
    ///
    /// Every other outcome is an [`Error`].
    fn send(&self, request: ApiRequest)
    -> impl Future<Output = Result<ResponseBody, Error>> + Send;
}
