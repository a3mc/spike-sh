//! Identifiers of an incident listed in a write response.
//!
//! Owns the lenient first pass over trigger and action responses: it reads
//! `counterId` and `_id` without decoding the rest of the record, so the
//! incident a write concerns is found and named even when its record does
//! not decode. Must not decide an operation's outcome. Depends on `domain`
//! and `wire`.

use serde::Deserialize;

use super::wire::lenient;
use crate::domain::IncidentId;

/// `counterId` and `_id` of one incident; each is `None` when absent or not a string.
#[derive(Deserialize)]
pub struct IncidentRef {
    #[serde(rename = "counterId", default, deserialize_with = "lenient")]
    counter_id: Option<String>,
    #[serde(rename = "_id", default, deserialize_with = "lenient")]
    object_id: Option<String>,
}

impl IncidentRef {
    /// True when either identifier equals `id`; Spike.sh accepts both forms in requests.
    pub fn matches(&self, id: &IncidentId) -> bool {
        [&self.counter_id, &self.object_id]
            .into_iter()
            .flatten()
            .any(|value| value == id.as_str())
    }

    /// True when the record carries at least one identifier.
    pub const fn is_identified(&self) -> bool {
        self.counter_id.is_some() || self.object_id.is_some()
    }

    /// Counter-form identifier, when present and valid.
    pub fn counter_id(&self) -> Option<IncidentId> {
        // An invalid value is reported as absent; the caller still reports
        // the write as accepted.
        self.counter_id
            .as_deref()
            .and_then(|value| IncidentId::new(value).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> IncidentRef {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn matches_either_identifier_form() {
        let reference = parse(r#"{"counterId":"ops-1","_id":"0123456789abcdef01234568"}"#);
        assert!(reference.matches(&IncidentId::new("ops-1").unwrap()));
        assert!(reference.matches(&IncidentId::new("0123456789abcdef01234568").unwrap()));
        assert!(!reference.matches(&IncidentId::new("ops-2").unwrap()));
    }

    #[test]
    fn non_string_identifiers_are_absent() {
        assert!(!parse(r#"{"counterId":17,"_id":null,"status":"RES"}"#).is_identified());
        assert!(parse(r#"{"_id":"0123456789abcdef01234568"}"#).is_identified());
    }

    #[test]
    fn invalid_counter_id_is_not_reported() {
        assert_eq!(
            parse(r#"{"counterId":"ops-1"}"#).counter_id(),
            Some(IncidentId::new("ops-1").unwrap())
        );
        assert_eq!(parse(r#"{"counterId":"ops.1"}"#).counter_id(), None);
    }
}
