//! Integration token.
//!
//! Owns the value that selects which integration, and therefore which
//! escalation policy, an incident is created on. Whoever holds the token can
//! page the responders, so it is wiped on drop and absent from `Debug`
//! output. Depends on `identifier_error`.

use std::fmt;

use zeroize::Zeroizing;

use super::identifier_error::{self, IdentifierError, is_token_byte};

const MAX_INTEGRATION_TOKEN_BYTES: usize = 128;

/// Token of one Spike.sh integration.
///
/// Wiped on drop, as are the request body built from it and the response
/// buffer it is decoded from. Not wiped: the internal buffers of hyper,
/// rustls, and serde_json.
#[derive(Clone, PartialEq, Eq)]
pub struct IntegrationToken(Zeroizing<String>);

impl IntegrationToken {
    /// Validates and wraps an integration token.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = Zeroizing::new(value.into());
        identifier_error::check(&value, MAX_INTEGRATION_TOKEN_BYTES, is_token_byte)?;
        Ok(Self(value))
    }

    /// The token itself. Treat the returned value as a credential.
    pub fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<String> for IntegrationToken {
    type Error = IdentifierError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl fmt::Debug for IntegrationToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IntegrationToken(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_is_redacted() {
        let token = IntegrationToken::new("0000aaaa1111bbbb2222").unwrap();
        assert_eq!(format!("{token:?}"), "IntegrationToken(<redacted>)");
        assert_eq!(token.expose(), "0000aaaa1111bbbb2222");
    }

    #[test]
    fn rejects_urls_and_empty_input() {
        assert_eq!(
            IntegrationToken::new("").unwrap_err(),
            IdentifierError::Empty
        );
        assert_eq!(
            IntegrationToken::new("https://hooks.example.invalid/abc/push-events").unwrap_err(),
            IdentifierError::InvalidCharacter
        );
    }
}
