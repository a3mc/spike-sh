//! Reading an incident and its activity log.
//!
//! Owns `GET /incidents/{id}` and `GET /incidents/{id}/activity-log`.
//! Depends on `domain`, `json_body`, and `wire`.

use serde::Deserialize;

use super::json_body;
use super::wire::{ActivityLogRecord, IncidentRecord};
use crate::domain::{ActivityLog, ApiRequest, Error, Incident, IncidentId, TeamId, Transport};

#[derive(Deserialize)]
struct IncidentResponse {
    incident: Option<IncidentRecord>,
}

/// Current state of the incident.
pub async fn incident<T: Transport>(
    transport: &T,
    team: &TeamId,
    id: &IncidentId,
) -> Result<Incident, Error> {
    let request = ApiRequest::get(format!("/incidents/{}", id.as_str())).for_team(team);
    let response: IncidentResponse = json_body::decode(&transport.send(request).await?)?;
    response
        .incident
        .map(IncidentRecord::into_incident)
        .ok_or(Error::NotFound)
}

/// Activity recorded for the incident: alerts sent, escalations, state changes.
pub async fn activity_log<T: Transport>(
    transport: &T,
    team: &TeamId,
    id: &IncidentId,
) -> Result<ActivityLog, Error> {
    let path = format!("/incidents/{}/activity-log", id.as_str());
    let request = ApiRequest::get(path).for_team(team);
    let record: ActivityLogRecord = json_body::decode(&transport.send(request).await?)?;
    let log = record.into_log();
    if log.skipped() > 0 {
        tracing::warn!(
            skipped = log.skipped(),
            "activity entries did not decode and were skipped"
        );
    }
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::super::recorded_transport::RecordedTransport;
    use super::*;
    use crate::domain::{HttpMethod, IncidentStatus};

    const TEAM: &str = "0123456789abcdef01234567";

    fn team() -> TeamId {
        TeamId::new(TEAM).unwrap()
    }

    fn id() -> IncidentId {
        IncidentId::new("ops-1").unwrap()
    }

    #[tokio::test]
    async fn incident_is_read_from_its_path() {
        let transport = RecordedTransport::replying(
            r#"{"org":{"name":"dropped"},"incident":{"counterId":"ops-1","status":"ACK"}}"#,
        );
        let incident = incident(&transport, &team(), &id()).await.unwrap();
        assert_eq!(incident.status(), IncidentStatus::Acknowledged);
        let request = transport.only_request();
        assert_eq!(request.method(), HttpMethod::Get);
        assert_eq!(request.path(), "/incidents/ops-1");
        assert!(request.body().is_none());
    }

    #[tokio::test]
    async fn success_without_an_incident_is_not_found() {
        let transport = RecordedTransport::replying("{}");
        assert_eq!(
            incident(&transport, &team(), &id()).await.unwrap_err(),
            Error::NotFound
        );
    }

    #[tokio::test]
    async fn activity_log_is_read_from_its_path() {
        let transport = RecordedTransport::replying(
            r#"{"activities":[{"action":{"parent":"alert","child":"phone"},
                "alertStatus":"sent","createdAt":"2026-01-01T00:00:00.000Z"}],"hasMore":false}"#,
        );
        let log = activity_log(&transport, &team(), &id()).await.unwrap();
        assert_eq!(log.alerts().count(), 1);
        assert_eq!(
            transport.only_request().path(),
            "/incidents/ops-1/activity-log"
        );
    }
}
