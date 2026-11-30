//! One request to the API, independent of the HTTP library.
//!
//! Owns the description the service area hands to a transport. Depends on
//! `team_id`.

use std::fmt;

use zeroize::Zeroizing;

use super::team_id::TeamId;

/// HTTP method of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
}

/// Method, path, team scope, and optional JSON body of one request.
///
/// The body can hold an integration token and is wiped on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiRequest {
    method: HttpMethod,
    path: String,
    team: Option<TeamId>,
    body: Option<Zeroizing<Vec<u8>>>,
}

impl ApiRequest {
    /// A `GET` request for `path`, which starts with `/`.
    pub fn get(path: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Get,
            path: path.into(),
            team: None,
            body: None,
        }
    }

    /// A `POST` request for `path` with a JSON body.
    pub fn post(path: impl Into<String>, body: impl Into<Zeroizing<Vec<u8>>>) -> Self {
        Self {
            method: HttpMethod::Post,
            path: path.into(),
            team: None,
            body: Some(body.into()),
        }
    }

    /// Scopes the request to a team through the `x-team-id` header.
    #[must_use]
    pub fn for_team(mut self, team: &TeamId) -> Self {
        self.team = Some(team.clone());
        self
    }

    /// HTTP method.
    pub const fn method(&self) -> HttpMethod {
        self.method
    }

    /// Path below the API base URL.
    pub const fn path(&self) -> &str {
        self.path.as_str()
    }

    /// Team the request is scoped to.
    pub const fn team(&self) -> Option<&TeamId> {
        self.team.as_ref()
    }

    /// JSON body, as recorded by the test transport.
    #[cfg(test)]
    pub fn body(&self) -> Option<&[u8]> {
        self.body.as_deref().map(Vec::as_slice)
    }

    /// Moves the JSON body out of the request, leaving none.
    pub const fn take_body(&mut self) -> Option<Zeroizing<Vec<u8>>> {
        self.body.take()
    }
}

// [SECURITY] The body can hold an integration token; `Debug` reports its size only.
impl fmt::Debug for ApiRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiRequest")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("team", &self.team)
            .field("body_bytes", &self.body.as_ref().map(|body| body.len()))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_omits_the_body() {
        let request = ApiRequest::post(
            "/incidents/create",
            b"{\"integrationWebhook\":\"secret-token\"}".to_vec(),
        );
        let debug = format!("{request:?}");
        assert!(!debug.contains("secret-token"));
        assert!(debug.contains("body_bytes"));
    }

    #[test]
    fn taken_body_leaves_the_request_without_one() {
        let mut request = ApiRequest::post("/incidents/resolve", b"{}".to_vec());
        assert_eq!(
            request.take_body().as_deref().map(Vec::as_slice),
            Some(&b"{}"[..])
        );
        assert_eq!(request.body(), None);
        assert_eq!(request.method(), HttpMethod::Post);
    }
}
