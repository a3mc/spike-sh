//! Integration discovery.
//!
//! Owns `GET /integrations`, the source of the token an alert is triggered
//! with. Skipped and missing entries are logged and reported in the
//! returned `IntegrationList`. Depends on `domain`, `json_body`, and `wire`.

use super::json_body;
use super::wire::IntegrationListRecord;
use crate::domain::{ApiRequest, Error, IntegrationList, TeamId, Transport};

const INTEGRATIONS_PATH: &str = "/integrations";

/// Integrations of the team, as returned in the first page of the listing.
pub async fn integrations<T: Transport>(
    transport: &T,
    team: &TeamId,
) -> Result<IntegrationList, Error> {
    let request = ApiRequest::get(INTEGRATIONS_PATH).for_team(team);
    let record: IntegrationListRecord = json_body::decode(&transport.send(request).await?)?;
    let list = record.into_list();
    if list.skipped() > 0 {
        tracing::warn!(
            skipped = list.skipped(),
            "integrations in the listing did not decode and were skipped"
        );
    }
    if list.is_truncated() {
        tracing::warn!("integration listing holds fewer entries than the API's total");
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::super::recorded_transport::RecordedTransport;
    use super::*;

    #[tokio::test]
    async fn integrations_are_listed_for_the_team() {
        let transport = RecordedTransport::replying(
            r#"{"totalIntegrations":1,"integrations":[
                {"customName":"Critical alert","token":"0000aaaa1111bbbb","disabled":false}]}"#,
        );
        let team = TeamId::new("0123456789abcdef01234567").unwrap();
        let found = integrations(&transport, &team).await.unwrap();
        assert_eq!(found.items().len(), 1);
        assert_eq!(found.items()[0].name(), Some("Critical alert"));
        assert_eq!(found.skipped(), 0);
        let request = transport.only_request();
        assert_eq!(request.path(), "/integrations");
        assert_eq!(request.team(), Some(&team));
    }
}
