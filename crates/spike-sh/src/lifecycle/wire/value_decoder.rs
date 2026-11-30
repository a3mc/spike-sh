//! Field decoders from wire values into validated domain values.
//!
//! Owns the `deserialize_with` functions that turn a JSON string into an
//! identifier, a token, or an enum variant, so that domain types need no
//! serde impl. Error messages are fixed strings and never quote the input.
//! Depends on `domain` and `lenient`.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use super::lenient::lenient;
use crate::domain::{IncidentId, IncidentStatus, IntegrationToken, Priority, Severity, TeamId};

/// A string validated by `IncidentId::new`.
pub fn incident_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<IncidentId, D::Error> {
    IncidentId::new(String::deserialize(deserializer)?)
        .map_err(|_| D::Error::custom("invalid incident id"))
}

/// A string validated by `TeamId::new`.
pub fn team_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TeamId, D::Error> {
    TeamId::new(String::deserialize(deserializer)?).map_err(|_| D::Error::custom("invalid team id"))
}

/// A string validated by `IntegrationToken::new`, which wipes it on drop.
pub fn integration_token<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<IntegrationToken, D::Error> {
    IntegrationToken::new(String::deserialize(deserializer)?)
        .map_err(|_| D::Error::custom("invalid integration token"))
}

/// One of the status wire values; any other value is an error.
pub fn incident_status<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<IncidentStatus, D::Error> {
    let value = String::deserialize(deserializer)?;
    IncidentStatus::from_wire(&value).ok_or_else(|| D::Error::custom("unknown incident status"))
}

/// A priority wire value; `null` and any other value decode to `None`.
pub fn lenient_priority<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Priority>, D::Error> {
    let value: Option<String> = lenient(deserializer)?;
    Ok(value.as_deref().and_then(Priority::from_wire))
}

/// A severity wire value; `null` and any other value decode to `None`.
pub fn lenient_severity<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Severity>, D::Error> {
    let value: Option<String> = lenient(deserializer)?;
    Ok(value.as_deref().and_then(Severity::from_wire))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn json(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn identifiers_apply_validation() {
        assert_eq!(incident_id(json("\"ops-7\"")).unwrap().as_str(), "ops-7");
        assert!(incident_id(json("\"ops/7\"")).is_err());
        assert!(incident_id(json("7")).is_err());
        let team = team_id(json("\"0123456789abcdef01234567\"")).unwrap();
        assert_eq!(team.as_str(), "0123456789abcdef01234567");
        assert!(team_id(json("\"ops\"")).is_err());
        assert!(integration_token(json("\"abc123\"")).is_ok());
        assert!(integration_token(json("\"abc 123\"")).is_err());
    }

    #[test]
    fn status_is_strict() {
        assert_eq!(
            incident_status(json("\"ACK\"")).unwrap(),
            IncidentStatus::Acknowledged
        );
        for text in ["\"triggered\"", "\"MUTED\"", "null", "1"] {
            assert!(incident_status(json(text)).is_err(), "{text}");
        }
    }

    #[test]
    fn error_message_does_not_quote_the_input() {
        let error = integration_token(json("\"secret value\"")).unwrap_err();
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn priority_and_severity_are_lenient() {
        assert_eq!(
            lenient_priority(json("\"p5\"")).unwrap(),
            Some(Priority::P5)
        );
        assert_eq!(
            lenient_severity(json("\"sev3\"")).unwrap(),
            Some(Severity::Sev3)
        );
        for text in ["\"p6\"", "\"\"", "null", "3", "{}"] {
            assert_eq!(lenient_priority(json(text)).unwrap(), None, "{text}");
            assert_eq!(lenient_severity(json(text)).unwrap(), None, "{text}");
        }
    }
}
