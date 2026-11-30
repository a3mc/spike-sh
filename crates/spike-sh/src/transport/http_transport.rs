//! HTTPS implementation of the transport boundary.
//!
//! Owns the HTTP client, the credential header, the mapping from status
//! codes to errors, the response size limit, and the retry loop. Must not
//! log or return header values or bodies, or repeat a write that may have
//! reached the API. Depends on `domain`, `attempt_failure`, and
//! `retry_policy`.

use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use bytes::Bytes;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, Response};

use super::attempt_failure::{AttemptFailure, Stage};
use super::retry_policy::RetryPolicy;
use zeroize::Zeroizing;

use crate::domain::{ApiKey, ApiRequest, Error, HttpMethod, ResponseBody, Transport};

const API_BASE_URL: &str = "https://api.spike.sh";
const API_KEY_HEADER: &str = "x-api-key";
const TEAM_ID_HEADER: &str = "x-team-id";
const JSON_CONTENT_TYPE: &str = "application/json";
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const HTTP_REQUEST_TIMEOUT: u16 = 408;

/// Sends requests to `https://api.spike.sh`.
///
/// Redirects are not followed: a redirect target would otherwise receive
/// the `x-api-key` header. Proxy variables in the environment
/// (`HTTPS_PROXY`, `ALL_PROXY`, `HTTP_PROXY`) are ignored and every request
/// connects to the API directly. No `User-Agent` is sent.
pub struct HttpTransport {
    client: Client,
    base_url: String,
    api_key: RwLock<ApiKey>,
    retry: RetryPolicy,
}

impl HttpTransport {
    /// A transport for the production API.
    ///
    /// `request_timeout` bounds one attempt from the first byte sent to the
    /// last byte received; `connect_timeout` bounds connection setup.
    pub fn new(
        api_key: ApiKey,
        request_timeout: Duration,
        connect_timeout: Duration,
        retry: RetryPolicy,
    ) -> Result<Self, Error> {
        // [SECURITY] `no_proxy()` stops reqwest from reading proxy variables:
        // a proxy would see the credentials and decide whether alerts arrive.
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .no_proxy()
            .timeout(request_timeout)
            .connect_timeout(connect_timeout)
            .build()
            .map_err(|_| Error::ClientBuild)?;
        Ok(Self {
            client,
            base_url: API_BASE_URL.to_owned(),
            api_key: RwLock::new(api_key),
            retry,
        })
    }

    /// Replaces the API key used by every later request.
    pub fn replace_api_key(&self, api_key: ApiKey) {
        // A poisoned lock still holds a valid key; the write proceeds.
        *self.api_key.write().unwrap_or_else(PoisonError::into_inner) = api_key;
    }

    fn api_key_header(&self) -> Result<HeaderValue, Error> {
        let guard = self.api_key.read().unwrap_or_else(PoisonError::into_inner);
        let key = Zeroizing::new(guard.expose().as_bytes().to_vec());
        drop(guard);
        sensitive_header(key)
    }

    async fn exchange(
        &self,
        request: &ApiRequest,
        body: Option<&Bytes>,
    ) -> Result<ResponseBody, AttemptFailure> {
        let method = match request.method() {
            HttpMethod::Get => Method::GET,
            HttpMethod::Post => Method::POST,
        };
        let url = format!("{}{}", self.base_url, request.path());
        let api_key = self
            .api_key_header()
            .map_err(|error| AttemptFailure::new(error, Stage::NotSent))?;
        let mut builder = self
            .client
            .request(method, url)
            .header(API_KEY_HEADER, api_key);
        if let Some(team) = request.team() {
            builder = builder.header(TEAM_ID_HEADER, team.as_str());
        }
        if let Some(body) = body {
            // Reference-counted handle to the one wiped buffer; no copy per attempt.
            builder = builder
                .header(CONTENT_TYPE, JSON_CONTENT_TYPE)
                .body(body.clone());
        }
        let response = builder
            .send()
            .await
            .map_err(|error| AttemptFailure::new(network_error(&error), send_stage(&error)))?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            let error = status_error(status, response.headers());
            return Err(AttemptFailure::new(error, Stage::Status(status)));
        }
        read_capped(response)
            .await
            .map_err(|error| AttemptFailure::new(error, Stage::Body(status)))
    }
}

impl Transport for HttpTransport {
    async fn send(&self, mut request: ApiRequest) -> Result<ResponseBody, Error> {
        // reqwest and the retry sleep panic outside a Tokio runtime. A
        // runtime without the IO or time driver cannot be detected: Tokio
        // has no public API for it.
        if tokio::runtime::Handle::try_current().is_err() {
            tracing::warn!("Spike.sh API call polled outside a Tokio runtime");
            return Err(Error::NoRuntime);
        }
        let body = request.take_body().map(shared_body);
        let mut attempt = 1_u32;
        loop {
            let failure = match self.exchange(&request, body.as_ref()).await {
                Ok(body) => return Ok(body),
                Err(failure) => failure,
            };
            let (error, retry_allowed) = failure.settle(request.method());
            let delay = if retry_allowed {
                self.retry.delay_before_retry(attempt, &error)
            } else {
                None
            };
            let Some(delay) = delay else {
                tracing::warn!(attempt, %error, "request to the Spike.sh API failed");
                return Err(error);
            };
            tracing::warn!(
                attempt,
                %error,
                delay_ms = delay.as_millis(),
                "request to the Spike.sh API failed; retrying"
            );
            tokio::time::sleep(delay).await;
            attempt = attempt.saturating_add(1);
        }
    }
}

/// Header value that holds `secret` without copying it, marked sensitive.
///
/// [SECURITY] `HeaderValue::from_maybe_shared` keeps a `Bytes` as is, so the
/// value refers to `secret`'s buffer, which is wiped when the last clone of
/// the header value is dropped.
fn sensitive_header(secret: Zeroizing<Vec<u8>>) -> Result<HeaderValue, Error> {
    let mut value =
        HeaderValue::from_maybe_shared(Bytes::from_owner(secret)).map_err(|_| Error::Encode)?;
    value.set_sensitive(true);
    Ok(value)
}

/// Request body shared by every attempt; the buffer is wiped when the last
/// clone, the one reqwest holds included, is dropped.
fn shared_body(body: Zeroizing<Vec<u8>>) -> Bytes {
    Bytes::from_owner(body)
}

/// Stage of a failure reported by `RequestBuilder::send`.
fn send_stage(error: &reqwest::Error) -> Stage {
    // A builder error or a connect error, connect timeout included, means
    // no byte of the request was written.
    if error.is_builder() || error.is_connect() {
        Stage::NotSent
    } else {
        Stage::Sent
    }
}

fn network_error(error: &reqwest::Error) -> Error {
    if error.is_timeout() {
        Error::Timeout
    } else {
        Error::Connection
    }
}

fn status_error(status: u16, headers: &HeaderMap) -> Error {
    match status {
        401 => Error::Unauthorized,
        403 => Error::Forbidden,
        404 => Error::NotFound,
        HTTP_REQUEST_TIMEOUT => Error::Timeout,
        429 => Error::RateLimited {
            retry_after: retry_after(headers),
        },
        500..=599 => Error::Server { status },
        _ => Error::Rejected { status },
    }
}

/// Parses `Retry-After` in its delay-seconds form (RFC 9110, section 10.2.3).
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}

async fn read_capped(mut response: Response) -> Result<ResponseBody, Error> {
    let announced = response
        .content_length()
        .and_then(|bytes| usize::try_from(bytes).ok())
        .unwrap_or(0)
        .min(MAX_RESPONSE_BYTES);
    let mut body = Zeroizing::new(Vec::with_capacity(announced));
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| network_error(&error))?
    {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(Error::ResponseTooLarge {
                max_bytes: MAX_RESPONSE_BYTES,
            });
        }
        append_wiping(&mut body, &chunk);
    }
    Ok(body)
}

/// Appends `chunk`; `body.len() + chunk.len()` must not exceed `MAX_RESPONSE_BYTES`.
///
/// [SECURITY] The body can hold integration tokens. `Vec` growth frees the
/// old buffer without wiping it, so growth moves the content into a new
/// buffer and drops the old one through `Zeroizing`.
fn append_wiping(body: &mut ResponseBody, chunk: &[u8]) {
    let needed = body.len().saturating_add(chunk.len());
    if needed > body.capacity() {
        let capacity = needed
            .max(body.capacity().saturating_mul(2))
            .min(MAX_RESPONSE_BYTES)
            .max(needed);
        let mut grown = Zeroizing::new(Vec::with_capacity(capacity));
        grown.extend_from_slice(body);
        *body = grown;
    }
    body.extend_from_slice(chunk);
}

#[cfg(test)]
impl HttpTransport {
    /// A transport aimed at a local plain-HTTP test server.
    pub fn for_test_server(base_url: &str, api_key: ApiKey, retry: RetryPolicy) -> Self {
        let client = Client::builder()
            .redirect(Policy::none())
            .no_proxy()
            .timeout(Duration::from_millis(500))
            .build()
            .unwrap();
        Self {
            client,
            base_url: base_url.to_owned(),
            api_key: RwLock::new(api_key),
            retry,
        }
    }
}

#[cfg(test)]
#[path = "http_transport_tests.rs"]
mod http_transport_tests;
