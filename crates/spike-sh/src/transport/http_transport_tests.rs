//! Tests of `HttpTransport` against a local HTTP server.

use std::future::Future;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

use wiremock::matchers::{body_bytes, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::domain::TeamId;

const TEAM: &str = "0123456789abcdef01234567";
// Longer than the 500 ms request timeout of `for_test_server`.
const STALL: Duration = Duration::from_secs(2);
const SUCCESS_HEAD_THEN_STALL: &[u8] = b"HTTP/1.1 200 OK\r\ncontent-length: 64\r\n\r\n{";

/// A loopback server that reads each request, writes `reply`, and stalls.
///
/// Returns its URL and the number of connections it accepted.
fn stalling_server(reply: &'static [u8]) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let accepted = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&accepted);
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            counter.fetch_add(1, Ordering::SeqCst);
            thread::spawn(move || {
                let mut request = [0_u8; 4096];
                if stream.read(&mut request).is_ok() && stream.write_all(reply).is_ok() {
                    thread::sleep(STALL);
                }
            });
        }
    });
    (url, accepted)
}

fn post() -> ApiRequest {
    ApiRequest::post("/incidents/resolve", b"{\"ids\":[\"ops-1\"]}".to_vec())
}

fn fast_retry(max_attempts: u32) -> RetryPolicy {
    RetryPolicy::new(
        max_attempts,
        Duration::from_millis(2),
        Duration::from_millis(10),
    )
}

fn local_transport(url: &str, retry: RetryPolicy) -> HttpTransport {
    HttpTransport::for_test_server(url, ApiKey::new("key-one").unwrap(), retry)
}

fn transport(server: &MockServer, retry: RetryPolicy) -> HttpTransport {
    local_transport(&server.uri(), retry)
}

/// URL of a loopback port that was bound and released: nothing listens on it.
fn unbound_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

fn production_transport() -> HttpTransport {
    HttpTransport::new(
        ApiKey::new("key-one").unwrap(),
        Duration::from_secs(1),
        Duration::from_secs(1),
        RetryPolicy::single_attempt(),
    )
    .unwrap()
}

#[tokio::test]
async fn sends_credentials_team_and_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/incidents/resolve"))
        .and(header("x-api-key", "key-one"))
        .and(header("x-team-id", TEAM))
        .and(header("content-type", "application/json"))
        .and(body_bytes(b"{\"ids\":[\"ops-1\"]}".to_vec()))
        .respond_with(ResponseTemplate::new(200).set_body_string("{\"success\":true}"))
        .expect(1)
        .mount(&server)
        .await;
    let request = post().for_team(&TeamId::new(TEAM).unwrap());
    let body = transport(&server, fast_retry(1))
        .send(request)
        .await
        .unwrap();
    assert_eq!(body.as_slice(), b"{\"success\":true}");
}

#[tokio::test]
async fn sends_no_user_agent_and_no_team_header_unless_scoped() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    transport(&server, fast_retry(1))
        .send(ApiRequest::get("/teams/get-all-teams"))
        .await
        .unwrap();
    let received = server.received_requests().await.unwrap();
    assert_eq!(received.len(), 1);
    assert!(!received[0].headers.contains_key("user-agent"));
    assert!(!received[0].headers.contains_key("x-team-id"));
}

#[tokio::test]
async fn maps_status_codes_to_errors() {
    for (status, expected) in [
        (401, Error::Unauthorized),
        (403, Error::Forbidden),
        (404, Error::NotFound),
        (422, Error::Rejected { status: 422 }),
        (503, Error::Server { status: 503 }),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(status).set_body_string("{\"secret\":\"body\"}"))
            .mount(&server)
            .await;
        let result = transport(&server, fast_retry(1))
            .send(ApiRequest::get("/incidents/ops-1"))
            .await;
        assert_eq!(result, Err(expected));
    }
}

#[tokio::test]
async fn retries_server_errors_up_to_the_attempt_limit() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .expect(3)
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(3))
        .send(ApiRequest::get("/incidents/ops-1"))
        .await;
    assert_eq!(result, Err(Error::Server { status: 500 }));
}

#[tokio::test]
async fn recovers_when_a_later_attempt_succeeds() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .expect(1)
        .mount(&server)
        .await;
    let body = transport(&server, fast_retry(4))
        .send(ApiRequest::get("/incidents/ops-1"))
        .await
        .unwrap();
    assert_eq!(body.as_slice(), b"ok");
}

#[tokio::test]
async fn does_not_retry_permanent_errors() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(4))
        .send(ApiRequest::get("/orgs/info"))
        .await;
    assert_eq!(result, Err(Error::Unauthorized));
}

#[tokio::test]
async fn rate_limit_reports_retry_after_and_is_retried() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "7"))
        .expect(2)
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(2))
        .send(ApiRequest::get("/incidents/ops-1"))
        .await;
    assert_eq!(
        result,
        Err(Error::RateLimited {
            retry_after: Some(Duration::from_secs(7))
        })
    );
}

#[tokio::test]
async fn slow_response_is_a_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(5)))
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(1))
        .send(ApiRequest::get("/incidents/ops-1"))
        .await;
    assert_eq!(result, Err(Error::Timeout));
}

#[tokio::test]
async fn write_is_not_retried_after_a_success_status() {
    let (url, accepted) = stalling_server(SUCCESS_HEAD_THEN_STALL);
    let transport = local_transport(&url, fast_retry(3));
    let result = transport.send(post()).await;
    assert_eq!(result, Err(Error::ResponseLost { status: Some(200) }));
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn write_is_not_retried_when_no_status_arrives() {
    let (url, accepted) = stalling_server(b"");
    let transport = local_transport(&url, fast_retry(3));
    let result = transport.send(post()).await;
    assert_eq!(result, Err(Error::ResponseLost { status: None }));
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn read_is_retried_after_a_stalled_body() {
    let (url, accepted) = stalling_server(SUCCESS_HEAD_THEN_STALL);
    let transport = local_transport(&url, fast_retry(2));
    let result = transport.send(ApiRequest::get("/incidents/ops-1")).await;
    assert_eq!(result, Err(Error::Timeout));
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn write_is_not_retried_after_a_server_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503))
        .expect(1)
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(3)).send(post()).await;
    assert_eq!(result, Err(Error::ResponseLost { status: Some(503) }));
}

#[tokio::test]
async fn write_is_retried_after_a_rate_limit() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429))
        .expect(2)
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(2)).send(post()).await;
    assert_eq!(result, Err(Error::RateLimited { retry_after: None }));
}

#[tokio::test]
async fn unreachable_server_is_a_connection_error_for_reads_and_writes() {
    let transport = local_transport(&unbound_url(), fast_retry(2));
    for request in [post(), ApiRequest::get("/orgs/info")] {
        assert_eq!(transport.send(request).await, Err(Error::Connection));
    }
}

#[tokio::test]
async fn redirects_are_not_followed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/orgs/info"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/elsewhere"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/elsewhere"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(1))
        .send(ApiRequest::get("/orgs/info"))
        .await;
    assert_eq!(result, Err(Error::Rejected { status: 302 }));
}

#[tokio::test]
async fn replaced_key_is_used_by_later_requests() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("x-api-key", "key-two"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    let transport = transport(&server, fast_retry(1));
    transport.replace_api_key(ApiKey::new("key-two").unwrap());
    transport.send(ApiRequest::get("/orgs/info")).await.unwrap();
}

#[tokio::test]
async fn retried_write_sends_the_same_body_and_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
        .expect(1)
        .mount(&server)
        .await;
    transport(&server, fast_retry(2))
        .send(post())
        .await
        .unwrap();
    let received = server.received_requests().await.unwrap();
    assert_eq!(received.len(), 2);
    for request in &received {
        assert_eq!(request.body, b"{\"ids\":[\"ops-1\"]}");
        assert_eq!(request.headers.get("x-api-key").unwrap(), "key-one");
        assert_eq!(
            request.headers.get("content-type").unwrap(),
            JSON_CONTENT_TYPE
        );
    }
}

#[test]
fn key_header_refers_to_the_wiped_buffer_and_is_sensitive() {
    let secret = Zeroizing::new(b"key-one".to_vec());
    let address = secret.as_ptr();
    let value = sensitive_header(secret).unwrap();
    assert!(value.is_sensitive());
    assert_eq!(value.as_bytes(), b"key-one");
    assert_eq!(value.as_bytes().as_ptr(), address);
    assert_eq!(format!("{value:?}"), "Sensitive");
}

#[test]
fn key_header_rejects_bytes_a_header_cannot_carry() {
    let secret = Zeroizing::new(b"key\r\nx-injected: 1".to_vec());
    assert_eq!(sensitive_header(secret).unwrap_err(), Error::Encode);
}

#[test]
fn body_clones_share_the_wiped_buffer() {
    let body = Zeroizing::new(b"{\"ids\":[\"ops-1\"]}".to_vec());
    let address = body.as_ptr();
    let shared = shared_body(body);
    let attempt = shared.clone();
    assert_eq!(shared.as_ptr(), address);
    assert_eq!(attempt.as_ptr(), address);
    assert_eq!(&attempt[..], b"{\"ids\":[\"ops-1\"]}");
}

#[test]
fn growth_keeps_the_content_and_the_cap() {
    let mut body: ResponseBody = Zeroizing::new(Vec::new());
    let mut expected = Vec::new();
    for round in 0..200_u8 {
        let chunk = vec![round; usize::from(round) * 7 + 1];
        append_wiping(&mut body, &chunk);
        expected.extend_from_slice(&chunk);
        assert!(body.capacity() <= MAX_RESPONSE_BYTES);
    }
    assert_eq!(body.as_slice(), expected.as_slice());
    let mut full: ResponseBody = Zeroizing::new(vec![0; MAX_RESPONSE_BYTES - 1]);
    append_wiping(&mut full, b"x");
    assert_eq!(full.len(), MAX_RESPONSE_BYTES);
    assert_eq!(full.capacity(), MAX_RESPONSE_BYTES);
}

#[tokio::test]
async fn large_response_arrives_intact() {
    let server = MockServer::start().await;
    let payload: Vec<u8> = (0..=255_u8).cycle().take(MAX_RESPONSE_BYTES / 2).collect();
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(payload.clone()))
        .mount(&server)
        .await;
    let body = transport(&server, fast_retry(1))
        .send(ApiRequest::get("/incidents/ops-1"))
        .await
        .unwrap();
    assert_eq!(body.as_slice(), payload.as_slice());
}

#[tokio::test]
async fn oversized_response_is_rejected() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b'x'; MAX_RESPONSE_BYTES + 1]))
        .mount(&server)
        .await;
    let result = transport(&server, fast_retry(1))
        .send(ApiRequest::get("/incidents/ops-1"))
        .await;
    assert_eq!(
        result,
        Err(Error::ResponseTooLarge {
            max_bytes: MAX_RESPONSE_BYTES
        })
    );
}

#[test]
fn polled_outside_a_runtime_is_an_error_not_a_panic() {
    let transport = local_transport(&unbound_url(), fast_retry(1));
    let mut future = pin!(transport.send(ApiRequest::get("/incidents/ops-1")));
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(
        future.as_mut().poll(&mut context),
        Poll::Ready(Err(Error::NoRuntime))
    );
}

#[test]
fn proxy_settings_from_the_environment_are_not_installed() {
    // reqwest lists `proxies` in `Debug` whenever a proxy matcher is
    // installed; without `no_proxy()` it installs the matcher that reads
    // `HTTPS_PROXY` / `ALL_PROXY`, whether or not they are set.
    let debug = format!("{:?}", production_transport().client);
    assert!(debug.starts_with("Client {"), "{debug}");
    assert!(!debug.contains("proxies"), "{debug}");
}

#[test]
fn production_transport_targets_the_https_api() {
    assert_eq!(production_transport().base_url, "https://api.spike.sh");
}
