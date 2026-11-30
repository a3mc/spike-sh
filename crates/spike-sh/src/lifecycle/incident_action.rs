//! Acknowledging and resolving an incident.
//!
//! Owns the `POST /incidents/acknowledge` and `POST /incidents/resolve`
//! exchange. The API answers HTTP 200 with an empty list when the incident
//! is already in the requested state or does not exist; that case is
//! reported as `Error::NoChange`. A response without the list, or with a
//! listed record that names no incident, is `Error::AcceptedUnreadable`; so
//! is a changed record that does not decode. Depends on `domain`,
//! `incident_ref`, `json_body`, and `wire`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::incident_ref::IncidentRef;
use super::json_body;
use super::wire::{IncidentRecord, Lenient};
use crate::domain::{ApiRequest, Error, Incident, IncidentId, TeamId, Transport};

const ACKNOWLEDGE_PATH: &str = "/incidents/acknowledge";
const RESOLVE_PATH: &str = "/incidents/resolve";

#[derive(Serialize)]
struct ActionBody<'a> {
    ids: [&'a str; 1],
}

#[derive(Deserialize)]
struct ActionResponse<T> {
    incidents: Option<ChangedIncidents<T>>,
}

#[derive(Deserialize)]
struct ChangedIncidents<T> {
    incidents: Option<Vec<T>>,
}

/// Acknowledges the incident and returns its new state.
pub async fn acknowledge<T: Transport>(
    transport: &T,
    team: &TeamId,
    id: &IncidentId,
) -> Result<Incident, Error> {
    change(transport, ACKNOWLEDGE_PATH, team, id).await
}

/// Resolves the incident and returns its new state.
pub async fn resolve<T: Transport>(
    transport: &T,
    team: &TeamId,
    id: &IncidentId,
) -> Result<Incident, Error> {
    change(transport, RESOLVE_PATH, team, id).await
}

async fn change<T: Transport>(
    transport: &T,
    path: &'static str,
    team: &TeamId,
    id: &IncidentId,
) -> Result<Incident, Error> {
    let body = json_body::encode(&ActionBody { ids: [id.as_str()] })?;
    let request = ApiRequest::post(path, body).for_team(team);
    let response = transport.send(request).await?;
    // The response may name the incident by `counterId` or `_id`, whichever
    // form the request used; the first pass reads only those two keys.
    let references: Vec<IncidentRef> = listed(&response)?;
    let Some((position, reference)) = references
        .iter()
        .enumerate()
        .find(|(_, reference)| reference.matches(id))
    else {
        // `NoChange` needs evidence: every listed record names another incident.
        return Err(if references.iter().all(IncidentRef::is_identified) {
            Error::NoChange
        } else {
            Error::AcceptedUnreadable { incident: None }
        });
    };
    // Second pass: only the matched record is decoded strictly, so an
    // unrelated record cannot hide the change.
    let records: Vec<Lenient<IncidentRecord>> = listed(&response)?;
    records
        .into_iter()
        .nth(position)
        .and_then(Lenient::into_known)
        .map(IncidentRecord::into_incident)
        .ok_or_else(|| Error::AcceptedUnreadable {
            incident: Some(reference.counter_id().unwrap_or_else(|| id.clone())),
        })
}

/// Elements of `incidents.incidents`, each decoded as `T`.
///
/// A response without that list shows no outcome and is reported as
/// `Error::AcceptedUnreadable`.
fn listed<T: DeserializeOwned>(body: &[u8]) -> Result<Vec<T>, Error> {
    let response: ActionResponse<T> = json_body::decode_accepted(body)?;
    response
        .incidents
        .and_then(|changed| changed.incidents)
        .ok_or(Error::AcceptedUnreadable { incident: None })
}

#[cfg(test)]
mod tests {
    use super::super::recorded_transport::RecordedTransport;
    use super::*;
    use crate::domain::IncidentStatus;

    const TEAM: &str = "0123456789abcdef01234567";

    fn team() -> TeamId {
        TeamId::new(TEAM).unwrap()
    }

    fn id() -> IncidentId {
        IncidentId::new("ops-1").unwrap()
    }

    #[tokio::test]
    async fn resolve_sends_the_id_and_returns_the_changed_incident() {
        let transport = RecordedTransport::replying(
            r#"{"success":true,"incidents":{"incidents":[
                {"counterId":"ops-1","status":"RES","org":{"billing":"dropped"}}],"skipped":[]}}"#,
        );
        let incident = resolve(&transport, &team(), &id()).await.unwrap();
        assert_eq!(incident.status(), IncidentStatus::Resolved);
        let request = transport.only_request();
        assert_eq!(request.path(), "/incidents/resolve");
        assert_eq!(request.body().unwrap(), br#"{"ids":["ops-1"]}"#);
    }

    #[tokio::test]
    async fn acknowledge_uses_its_own_path() {
        let transport = RecordedTransport::replying(
            r#"{"success":true,"incidents":{"incidents":[{"counterId":"ops-1","status":"ACK"}]}}"#,
        );
        let incident = acknowledge(&transport, &team(), &id()).await.unwrap();
        assert_eq!(incident.status(), IncidentStatus::Acknowledged);
        assert_eq!(transport.only_request().path(), "/incidents/acknowledge");
    }

    #[tokio::test]
    async fn list_without_the_incident_is_no_change() {
        for reply in [
            r#"{"success":true,"incidents":{"incidents":[],"skipped":[]}}"#,
            r#"{"success":true,"incidents":{"incidents":[{"counterId":"ops-2","status":"RES"}]}}"#,
        ] {
            let transport = RecordedTransport::replying(reply);
            assert_eq!(
                resolve(&transport, &team(), &id()).await,
                Err(Error::NoChange),
                "{reply}"
            );
        }
    }

    #[tokio::test]
    async fn object_id_form_matches_the_changed_incident() {
        let transport = RecordedTransport::replying(
            r#"{"incidents":{"incidents":[
                {"counterId":"ops-1","_id":"0123456789abcdef01234568","status":"RES"}]}}"#,
        );
        let object_id = IncidentId::new("0123456789abcdef01234568").unwrap();
        let incident = resolve(&transport, &team(), &object_id).await.unwrap();
        assert_eq!(incident.status(), IncidentStatus::Resolved);
        assert_eq!(incident.id().as_str(), "ops-1");
    }

    #[tokio::test]
    async fn response_without_the_change_list_is_accepted_unreadable() {
        for reply in [
            r#"{"success":true}"#,
            r#"{"success":true,"incidents":{}}"#,
            r#"{"success":true,"incidents":null}"#,
            r#"{"success":true,"incidents":{"incidents":null}}"#,
            r#"{"success":true,"incidents":{"incidents":[{"status":"RES"}]}}"#,
        ] {
            let transport = RecordedTransport::replying(reply);
            assert_eq!(
                resolve(&transport, &team(), &id()).await,
                Err(Error::AcceptedUnreadable { incident: None }),
                "{reply}"
            );
        }
    }

    #[tokio::test]
    async fn unreadable_changed_record_names_the_incident() {
        let transport = RecordedTransport::replying(
            r#"{"incidents":{"incidents":[{"counterId":"ops-1","status":"MUTED"}]}}"#,
        );
        assert_eq!(
            resolve(&transport, &team(), &id()).await,
            Err(Error::AcceptedUnreadable {
                incident: Some(id())
            })
        );
        let transport = RecordedTransport::replying(
            r#"{"incidents":{"incidents":[{"_id":"0123456789abcdef01234568","status":null}]}}"#,
        );
        let object_id = IncidentId::new("0123456789abcdef01234568").unwrap();
        assert_eq!(
            resolve(&transport, &team(), &object_id).await,
            Err(Error::AcceptedUnreadable {
                incident: Some(object_id)
            })
        );
    }

    #[tokio::test]
    async fn unreadable_unrelated_record_does_not_hide_the_change() {
        let transport = RecordedTransport::replying(
            r#"{"incidents":{"incidents":[
                {"counterId":"ops-2","status":"MUTED"},{"counterId":"ops-1","status":"RES"}]}}"#,
        );
        let incident = resolve(&transport, &team(), &id()).await.unwrap();
        assert_eq!(incident.status(), IncidentStatus::Resolved);
    }
}
