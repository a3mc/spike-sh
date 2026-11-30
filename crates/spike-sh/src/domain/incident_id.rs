//! Incident identifier.
//!
//! Owns validation of the value placed in `/incidents/{id}` paths and in the
//! `ids` array of action requests. Depends on `identifier_error`.

use std::fmt;
use std::str::FromStr;

use super::identifier_error::{self, IdentifierError, is_token_byte};

const MAX_INCIDENT_ID_BYTES: usize = 64;

/// Identifier of one incident.
///
/// Spike.sh accepts either the counter form `<team uid>-<number>` (for
/// example `ops-116`) or the 24-character hexadecimal `_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IncidentId(String);

impl IncidentId {
    /// Validates and wraps an incident identifier.
    pub fn new(value: impl Into<String>) -> Result<Self, IdentifierError> {
        let value = value.into();
        // [SECURITY] The value is interpolated into a URL path. Restricting the
        // alphabet rules out `/`, `?`, `#`, `%` and dot segments.
        identifier_error::check(&value, MAX_INCIDENT_ID_BYTES, is_token_byte)?;
        Ok(Self(value))
    }

    /// The identifier as sent on the wire.
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<String> for IncidentId {
    type Error = IdentifierError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl FromStr for IncidentId {
    type Err = IdentifierError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl From<IncidentId> for String {
    fn from(id: IncidentId) -> Self {
        id.0
    }
}

impl fmt::Display for IncidentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_counter_form_and_object_id_form() {
        assert_eq!(IncidentId::new("ops-116").unwrap().as_str(), "ops-116");
        assert!(IncidentId::new("0123456789abcdef01234567").is_ok());
    }

    #[test]
    fn rejects_empty_and_oversized_input() {
        assert_eq!(IncidentId::new(""), Err(IdentifierError::Empty));
        assert_eq!(
            IncidentId::new("a".repeat(MAX_INCIDENT_ID_BYTES + 1)),
            Err(IdentifierError::TooLong {
                max_bytes: MAX_INCIDENT_ID_BYTES
            })
        );
    }

    #[test]
    fn rejects_bytes_that_alter_a_url_path() {
        for input in [
            "ops/116",
            "../orgs",
            "ops-1?x=1",
            "ops-1#f",
            "ops%2F1",
            "ops 1",
            "ops-1\n",
        ] {
            assert_eq!(
                IncidentId::new(input),
                Err(IdentifierError::InvalidCharacter),
                "{input:?}"
            );
        }
    }
}
