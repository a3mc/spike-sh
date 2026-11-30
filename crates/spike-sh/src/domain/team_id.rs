//! Team identifier.
//!
//! Owns validation of the value sent in the `x-team-id` header. Depends on
//! `identifier_error`.

use std::fmt;
use std::str::FromStr;

use super::identifier_error::IdentifierError;

const TEAM_ID_BYTES: usize = 24;

/// Identifier of a team: its 24-character hexadecimal `_id`.
///
/// The team's short `uid` slug is not accepted by the API in this position.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TeamId(String);

impl TeamId {
    /// Validates and wraps a team identifier.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = value.into();
        if value.is_empty() {
            return Err(IdentifierError::Empty);
        }
        if value.len() != TEAM_ID_BYTES {
            return Err(IdentifierError::WrongLength {
                expected_bytes: TEAM_ID_BYTES,
            });
        }
        // [SECURITY] The value becomes an HTTP header; hex digits cannot carry
        // a line break or a second header.
        if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(IdentifierError::InvalidCharacter);
        }
        Ok(Self(value))
    }

    /// The identifier as sent on the wire.
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<String> for TeamId {
    type Error = IdentifierError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl FromStr for TeamId {
    type Err = IdentifierError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl From<TeamId> for String {
    fn from(id: TeamId) -> Self {
        id.0
    }
}

impl fmt::Display for TeamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_24_hex_digits() {
        let id = TeamId::new("0123456789abcdefABCDEF01").unwrap();
        assert_eq!(id.as_str(), "0123456789abcdefABCDEF01");
    }

    #[test]
    fn rejects_slug_and_wrong_length() {
        assert_eq!(TeamId::new(""), Err(IdentifierError::Empty));
        assert_eq!(
            TeamId::new("ops"),
            Err(IdentifierError::WrongLength {
                expected_bytes: TEAM_ID_BYTES
            })
        );
    }

    #[test]
    fn rejects_non_hex_bytes() {
        assert_eq!(
            TeamId::new("0123456789abcdefABCDEF\r\n"),
            Err(IdentifierError::InvalidCharacter)
        );
        assert_eq!(
            TeamId::new("0123456789abcdefABCDEFzz"),
            Err(IdentifierError::InvalidCharacter)
        );
    }
}
