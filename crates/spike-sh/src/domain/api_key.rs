//! Organisation API key.
//!
//! Owns the credential sent in the `x-api-key` header. The value is wiped
//! on drop and is absent from `Debug` output; the type implements neither
//! `Display` nor `Serialize`. Depends on `identifier_error`.

use std::fmt;

use zeroize::Zeroizing;

use super::identifier_error::{self, IdentifierError};

const MAX_API_KEY_BYTES: usize = 256;

/// Spike.sh API key.
///
/// The key grants access to the whole organisation account; the vendor
/// offers no scoped keys.
///
/// Wiped on drop, as is the header value built from it. Not wiped: the
/// internal buffers of hyper and rustls.
#[derive(Clone)]
pub struct ApiKey(Zeroizing<String>);

impl ApiKey {
    /// Validates and wraps an API key.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = Zeroizing::new(value.into());
        // [SECURITY] The value becomes an HTTP header; visible ASCII cannot
        // carry a line break or a second header.
        identifier_error::check(&value, MAX_API_KEY_BYTES, |byte| byte.is_ascii_graphic())?;
        Ok(Self(value))
    }

    /// The key itself, for the transport adapter only.
    pub(crate) fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_is_redacted() {
        let key = ApiKey::new("example-key-value").unwrap();
        assert_eq!(format!("{key:?}"), "ApiKey(<redacted>)");
        assert_eq!(key.expose(), "example-key-value");
    }

    #[test]
    fn rejects_empty_oversized_and_header_breaking_input() {
        assert_eq!(ApiKey::new("").unwrap_err(), IdentifierError::Empty);
        assert_eq!(
            ApiKey::new("k".repeat(MAX_API_KEY_BYTES + 1)).unwrap_err(),
            IdentifierError::TooLong {
                max_bytes: MAX_API_KEY_BYTES
            }
        );
        for input in ["key\r\nx-injected: 1", "key with space", "k\u{e9}y"] {
            assert_eq!(
                ApiKey::new(input).unwrap_err(),
                IdentifierError::InvalidCharacter
            );
        }
    }
}
