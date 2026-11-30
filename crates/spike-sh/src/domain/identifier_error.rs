//! Validation failure for identifiers and credentials.
//!
//! Owns the error type shared by `incident_id`, `team_id`, `api_key`, and
//! `integration_token`, and the length and alphabet check three of them use.
//! Must not carry the rejected input: a caller may have passed a credential
//! by mistake.

/// Reason an identifier or credential was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum IdentifierError {
    /// The input was empty.
    #[error("value is empty")]
    Empty,
    /// The input exceeded the accepted length.
    #[error("value is longer than {max_bytes} bytes")]
    TooLong {
        /// Upper bound in bytes.
        max_bytes: usize,
    },
    /// The input did not have the fixed length the identifier requires.
    #[error("value must be exactly {expected_bytes} bytes")]
    WrongLength {
        /// Required length in bytes.
        expected_bytes: usize,
    },
    /// The input contained a byte outside the accepted set.
    #[error("value contains a character outside the accepted set")]
    InvalidCharacter,
}

/// Rejects `value` when it is empty, longer than `max_bytes`, or holds a
/// byte for which `accepted` is false, checked in that order.
pub fn check(
    value: &str,
    max_bytes: usize,
    accepted: impl Fn(u8) -> bool,
) -> Result<(), IdentifierError> {
    if value.is_empty() {
        return Err(IdentifierError::Empty);
    }
    if value.len() > max_bytes {
        return Err(IdentifierError::TooLong { max_bytes });
    }
    if !value.bytes().all(accepted) {
        return Err(IdentifierError::InvalidCharacter);
    }
    Ok(())
}

/// ASCII letters, digits, `-`, and `_`.
pub const fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}
