//! Triggering an alert.
//!
//! Owns the `POST /incidents/create` request body and the interpretation of
//! its response. The body holds the integration token, the title, and the
//! optional priority and severity; nothing else. A response that shows no
//! outcome, or whose incident record does not decode, is
//! `Error::AcceptedUnreadable`. Depends on `domain`, `incident_ref`,
//! `json_body`, and `wire`.

use serde::{Deserialize, Serialize};

use super::incident_ref::IncidentRef;
use super::json_body;
use super::wire::IncidentRecord;
use crate::domain::{
    Alert, ApiRequest, Error, IntegrationToken, Priority, Severity, TeamId, Transport,
    TriggerOutcome,
};

const CREATE_PATH: &str = "/incidents/create";

#[derive(Serialize)]
struct TriggerBody<'a> {
    #[serde(rename = "integrationWebhook")]
    integration_token: &'a str,
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    severity: Option<&'static str>,
}

#[derive(Deserialize)]
struct TriggerResponse {
    existing_incident_found: Option<bool>,
    incident: Option<IncidentRecord>,
    data: Option<TriggerData>,
}

#[derive(Deserialize)]
struct TriggerProbe {
    incident: Option<IncidentRef>,
}

#[derive(Deserialize)]
struct TriggerData {
    #[serde(rename = "isSuppressed")]
    is_suppressed: Option<bool>,
}

/// Raises `alert` on the integration addressed by `token`.
///
/// The API stores the request body, token included, in the incident's
/// metadata; anyone who can read the incident in the dashboard can read it.
pub async fn trigger<T: Transport>(
    transport: &T,
    team: &TeamId,
    token: &IntegrationToken,
    alert: &Alert,
) -> Result<TriggerOutcome, Error> {
    let body = json_body::encode(&TriggerBody {
        integration_token: token.expose(),
        title: alert.title().as_str(),
        priority: alert.priority().map(Priority::as_wire),
        severity: alert.severity().map(Severity::as_wire),
    })?;
    let request = ApiRequest::post(CREATE_PATH, body).for_team(team);
    let response = transport.send(request).await?;
    json_body::decode_accepted::<TriggerResponse>(&response)
        .map_or_else(|_| Err(unreadable(&response)), outcome)
}

/// Error for an accepted trigger whose response did not decode.
///
/// A second, lenient pass reads only `incident.counterId`, so the error names
/// the incident that may be paging.
fn unreadable(body: &[u8]) -> Error {
    let incident = json_body::decode_accepted::<TriggerProbe>(body)
        .ok()
        .and_then(|probe| probe.incident)
        .and_then(|reference| reference.counter_id());
    Error::AcceptedUnreadable { incident }
}

fn outcome(response: TriggerResponse) -> Result<TriggerOutcome, Error> {
    let suppressed = response.data.and_then(|data| data.is_suppressed);
    match response.incident.map(IncidentRecord::into_incident) {
        Some(incident) if response.existing_incident_found == Some(true) => {
            Ok(TriggerOutcome::JoinedOpenIncident(incident))
        }
        Some(incident) => Ok(TriggerOutcome::Created(incident)),
        // `NotCreated` needs the API's suppression flag as evidence; without
        // an incident or the flag the response shows no outcome.
        None => suppressed
            .map(|suppressed| TriggerOutcome::NotCreated { suppressed })
            .ok_or(Error::AcceptedUnreadable { incident: None }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::recorded_transport::RecordedTransport;
    use super::*;
    use crate::domain::{HttpMethod, IncidentId, SpokenTitle};

    const TEAM: &str = "0123456789abcdef01234567";

    fn alert() -> Alert {
        Alert::new(SpokenTitle::new("Node seven offline").unwrap())
    }

    async fn run(transport: &RecordedTransport, alert: &Alert) -> Result<TriggerOutcome, Error> {
        let team = TeamId::new(TEAM).unwrap();
        let token = IntegrationToken::new("0000aaaa1111bbbb").unwrap();
        trigger(transport, &team, &token, alert).await
    }

    #[tokio::test]
    async fn body_holds_only_token_and_title() {
        let transport = RecordedTransport::replying(
            r#"{"existing_incident_found":false,"new_incident":true,
                "incident":{"counterId":"ops-1","status":"NACK"}}"#,
        );
        let outcome = run(&transport, &alert()).await.unwrap();
        assert!(matches!(&outcome, TriggerOutcome::Created(i) if i.id().as_str() == "ops-1"));
        let request = transport.only_request();
        assert_eq!(request.method(), HttpMethod::Post);
        assert_eq!(request.path(), "/incidents/create");
        assert_eq!(request.team().map(TeamId::as_str), Some(TEAM));
        assert_eq!(
            request.body().unwrap(),
            br#"{"integrationWebhook":"0000aaaa1111bbbb","title":"Node seven offline"}"#
        );
    }

    #[tokio::test]
    async fn body_carries_priority_and_severity_when_set() {
        let transport =
            RecordedTransport::replying(r#"{"incident":{"counterId":"ops-1","status":"NACK"}}"#);
        let alert = alert()
            .with_priority(Priority::P1)
            .with_severity(Severity::Sev2);
        let outcome = run(&transport, &alert).await.unwrap();
        assert!(matches!(outcome, TriggerOutcome::Created(_)));
        let body = String::from_utf8(transport.only_request().body().unwrap().to_vec()).unwrap();
        assert!(body.ends_with(r#""priority":"p1","severity":"sev2"}"#));
    }

    #[tokio::test]
    async fn open_incident_with_same_title_is_joined() {
        let transport = RecordedTransport::replying(
            r#"{"existing_incident_found":true,"new_incident":false,
                "incident":{"counterId":"ops-1","status":"ACK"}}"#,
        );
        let outcome = run(&transport, &alert()).await.unwrap();
        assert!(matches!(outcome, TriggerOutcome::JoinedOpenIncident(_)));
    }

    #[tokio::test]
    async fn suppression_flag_without_incident_is_not_created() {
        for suppressed in [true, false] {
            let reply = format!(r#"{{"data":{{"isSuppressed":{suppressed}}}}}"#);
            let outcome = run(&RecordedTransport::replying(&reply), &alert()).await;
            assert_eq!(outcome, Ok(TriggerOutcome::NotCreated { suppressed }));
        }
    }

    #[tokio::test]
    async fn response_without_evidence_is_accepted_unreadable() {
        for reply in [
            "{}",
            r#"{"success":false,"message":"x"}"#,
            r#"{"data":{}}"#,
            r#"{"incident":null,"data":{"isSuppressed":null}}"#,
        ] {
            let transport = RecordedTransport::replying(reply);
            assert_eq!(
                run(&transport, &alert()).await,
                Err(Error::AcceptedUnreadable { incident: None }),
                "{reply}"
            );
        }
    }

    #[tokio::test]
    async fn unreadable_incident_record_names_the_incident() {
        let transport = RecordedTransport::replying(
            r#"{"existing_incident_found":false,"incident":{"counterId":"ops-1","status":"MUTED"}}"#,
        );
        assert_eq!(
            run(&transport, &alert()).await,
            Err(Error::AcceptedUnreadable {
                incident: Some(IncidentId::new("ops-1").unwrap())
            })
        );
    }

    #[tokio::test]
    async fn null_flags_do_not_hide_a_created_incident() {
        let transport = RecordedTransport::replying(
            r#"{"existing_incident_found":null,"data":{"isSuppressed":null},
                "incident":{"counterId":"ops-1","status":"NACK"}}"#,
        );
        let outcome = run(&transport, &alert()).await.unwrap();
        assert!(matches!(outcome, TriggerOutcome::Created(_)));
    }

    #[tokio::test]
    async fn counter_id_length_boundary() {
        let longest = format!("ops-{}", "1".repeat(60));
        let reply = format!(r#"{{"incident":{{"counterId":"{longest}","status":"NACK"}}}}"#);
        let outcome = run(&RecordedTransport::replying(&reply), &alert()).await;
        assert!(matches!(outcome, Ok(TriggerOutcome::Created(_))));
        let reply = format!(r#"{{"incident":{{"counterId":"{longest}1","status":"NACK"}}}}"#);
        assert_eq!(
            run(&RecordedTransport::replying(&reply), &alert()).await,
            Err(Error::AcceptedUnreadable { incident: None })
        );
    }

    #[tokio::test]
    async fn transport_failure_is_returned() {
        let transport = RecordedTransport::failing(Error::Timeout);
        assert_eq!(run(&transport, &alert()).await.unwrap_err(), Error::Timeout);
    }
}
