//! Wire form of the API's incident object.
//!
//! Reads the subset `Incident` exposes; every other key the API returns is
//! dropped. `counterId` and `status` are strict, the rest lenient. Depends
//! on `domain`, `escalation_record`, `lenient`, and `value_decoder`.

use serde::Deserialize;

use super::escalation_record::EscalationRecord;
use super::lenient::lenient;
use super::value_decoder::{incident_id, incident_status, lenient_priority, lenient_severity};
use crate::domain::{Incident, IncidentId, IncidentStatus, Priority, Severity};

#[derive(Deserialize)]
pub struct IncidentRecord {
    #[serde(rename = "counterId", deserialize_with = "incident_id")]
    id: IncidentId,
    #[serde(deserialize_with = "incident_status")]
    status: IncidentStatus,
    #[serde(rename = "message", default, deserialize_with = "lenient")]
    title: Option<String>,
    #[serde(default, deserialize_with = "lenient_priority")]
    priority: Option<Priority>,
    #[serde(default, deserialize_with = "lenient_severity")]
    severity: Option<Severity>,
    #[serde(rename = "createdAt", default, deserialize_with = "lenient")]
    created_at: Option<String>,
    #[serde(rename = "updatedAt", default, deserialize_with = "lenient")]
    updated_at: Option<String>,
    #[serde(rename = "ongoingEscalation", default, deserialize_with = "lenient")]
    escalation: Option<EscalationRecord>,
}

impl IncidentRecord {
    /// The domain value.
    pub fn into_incident(self) -> Incident {
        Incident::new(self.id, self.status)
            .with_title(self.title)
            .with_ranking(self.priority, self.severity)
            .with_times(self.created_at, self.updated_at)
            .with_escalation(self.escalation.map(EscalationRecord::into_escalation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESPONSE_FRAGMENT: &str = r#"{
        "counterId": "ops-65",
        "counter": 65,
        "message": "Test alert one",
        "metadata": { "integrationWebhook": "00000000000000000000", "title": "Test alert one" },
        "status": "NACK",
        "NACK_at": "2026-01-01T10:00:00.000Z",
        "integration": "0123456789abcdef01234567",
        "teams": ["0123456789abcdef01234567"],
        "_id": "0123456789abcdef01234568",
        "createdAt": "2026-01-01T10:00:47.655Z",
        "updatedAt": "2026-01-01T10:00:47.655Z",
        "__v": 0
    }"#;

    fn parse(json: &str) -> Result<Incident, serde_json::Error> {
        serde_json::from_str::<IncidentRecord>(json).map(IncidentRecord::into_incident)
    }

    #[test]
    fn decodes_the_used_subset() {
        let incident = parse(RESPONSE_FRAGMENT).unwrap();
        assert_eq!(incident.id().as_str(), "ops-65");
        assert_eq!(incident.status(), IncidentStatus::Triggered);
        assert_eq!(incident.title(), Some("Test alert one"));
        assert_eq!(incident.priority(), None);
        assert_eq!(incident.severity(), None);
        assert_eq!(incident.created_at(), Some("2026-01-01T10:00:47.655Z"));
        assert_eq!(incident.updated_at(), Some("2026-01-01T10:00:47.655Z"));
        assert_eq!(incident.escalation(), None);
        let debug = format!("{incident:?}");
        assert!(!debug.contains("00000000000000000000"));
        assert!(!debug.contains("0123456789abcdef01234567"));
    }

    #[test]
    fn optional_fields_tolerate_null_and_unknown_values() {
        let incident = parse(
            r#"{"counterId":"ops-1","status":"RES","message":null,
            "priority":"","severity":"sev2","createdAt":17,"ongoingEscalation":"x"}"#,
        )
        .unwrap();
        assert_eq!(incident.status(), IncidentStatus::Resolved);
        assert_eq!(incident.title(), None);
        assert_eq!(incident.priority(), None);
        assert_eq!(incident.severity(), Some(Severity::Sev2));
        assert_eq!(incident.created_at(), None);
        assert_eq!(incident.escalation(), None);
    }

    #[test]
    fn escalation_is_carried_over() {
        let incident = parse(
            r#"{"counterId":"ops-1","status":"NACK","priority":"p1",
            "ongoingEscalation":{"status":"delayed","cursor":{"next":5,"repeat":0}}}"#,
        )
        .unwrap();
        assert_eq!(incident.priority(), Some(Priority::P1));
        let escalation = incident.escalation().unwrap();
        assert_eq!(escalation.status(), Some("delayed"));
        assert_eq!(escalation.next_step_at_unix_ms(), Some(5));
    }

    #[test]
    fn missing_or_invalid_id_and_status_fail() {
        for json in [
            r#"{"counterId":"ops-1"}"#,
            r#"{"counterId":"ops-1","status":"MUTED"}"#,
            r#"{"counterId":"ops-1","status":null}"#,
            r#"{"status":"NACK"}"#,
            r#"{"counterId":"ops/1","status":"NACK"}"#,
        ] {
            assert!(parse(json).is_err(), "{json}");
        }
    }
}
