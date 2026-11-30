//! Client handle.
//!
//! Owns the transport and the team every call is scoped to, and exposes one
//! method per supported operation. Depends on `lifecycle`, `domain`,
//! `transport`, and `client_config`.

use std::fmt;

use super::client_config::ClientConfig;
use crate::domain::{
    ActivityLog, Alert, ApiKey, Error, Incident, IncidentId, IntegrationList, IntegrationToken,
    TeamId, TriggerOutcome,
};
use crate::lifecycle;
use crate::transport::HttpTransport;

/// Client for one team of a Spike.sh organisation.
///
/// Share one client between tasks behind an `Arc`; every method takes `&self`.
///
/// Requires a Tokio 1.x runtime with the IO and time drivers enabled; see
/// the crate documentation.
pub struct SpikeClient {
    transport: HttpTransport,
    team: TeamId,
}

impl SpikeClient {
    /// Builds a client from the API key alone.
    ///
    /// Performs one request to find the team. A key that sees zero or
    /// several teams yields `Error::AmbiguousTeam`; use
    /// [`with_team`](Self::with_team) then.
    pub async fn connect(api_key: ApiKey, config: &ClientConfig) -> Result<Self, Error> {
        let transport = build_transport(api_key, config)?;
        let team = lifecycle::sole_team(&transport).await?;
        Ok(Self { transport, team })
    }

    /// Builds a client for a known team without any request.
    pub fn with_team(api_key: ApiKey, team: TeamId, config: &ClientConfig) -> Result<Self, Error> {
        let transport = build_transport(api_key, config)?;
        Ok(Self { transport, team })
    }

    /// Team every call is scoped to.
    pub const fn team(&self) -> &TeamId {
        &self.team
    }

    /// Replaces the API key for all later calls, for key rotation without a restart.
    pub fn set_api_key(&self, api_key: ApiKey) {
        self.transport.replace_api_key(api_key);
    }

    /// Integrations of the team; each carries the token [`trigger`](Self::trigger) needs.
    ///
    /// Only the first page of the listing is read. Check
    /// [`IntegrationList::skipped`] and [`IntegrationList::is_truncated`]
    /// before concluding that an integration does not exist.
    pub async fn integrations(&self) -> Result<IntegrationList, Error> {
        lifecycle::integrations(&self.transport, &self.team).await
    }

    /// Raises an alert on the integration addressed by `token`.
    ///
    /// The request is repeated only after a connect failure or HTTP 429.
    /// Once it may have reached the API, a failure is reported as
    /// `Error::ResponseLost`, and an unreadable success response as
    /// `Error::AcceptedUnreadable`; in both cases an incident may be open.
    ///
    /// `Error::ResponseLost` carries no incident identifier. To make sure a
    /// responder is paged, call `trigger` again with the same title. Spike.sh
    /// documents that a title matching an open incident on the integration
    /// is attached to it, reported here as
    /// [`TriggerOutcome::JoinedOpenIncident`]; the returned incident is the
    /// one to acknowledge or resolve later.
    pub async fn trigger(
        &self,
        token: &IntegrationToken,
        alert: &Alert,
    ) -> Result<TriggerOutcome, Error> {
        lifecycle::trigger(&self.transport, &self.team, token, alert).await
    }

    /// Acknowledges an incident.
    ///
    /// `Error::NoChange` when the incident exists and nothing changed; its
    /// `status` is the state read back, `Acknowledged` or `Resolved` for an
    /// incident that needs no acknowledgement. `Error::NotFound` when the
    /// API does not know the identifier. Both cost one extra read request.
    ///
    /// Repeated on the same terms as [`trigger`](Self::trigger).
    pub async fn acknowledge(&self, id: &IncidentId) -> Result<Incident, Error> {
        lifecycle::acknowledge(&self.transport, &self.team, id).await
    }

    /// Resolves an incident.
    ///
    /// `Error::NoChange` when the incident exists and nothing changed; the
    /// incident is resolved only when its `status` is `Resolved`.
    /// `Error::NotFound` when the API does not know the identifier: nothing
    /// was resolved, and an incident under another identifier keeps paging.
    /// Both cost one extra read request.
    ///
    /// Repeated on the same terms as [`trigger`](Self::trigger).
    pub async fn resolve(&self, id: &IncidentId) -> Result<Incident, Error> {
        lifecycle::resolve(&self.transport, &self.team, id).await
    }

    /// Current state of an incident.
    pub async fn incident(&self, id: &IncidentId) -> Result<Incident, Error> {
        lifecycle::incident(&self.transport, &self.team, id).await
    }

    /// Activity log of an incident: alerts sent, escalations, state changes.
    pub async fn activity(&self, id: &IncidentId) -> Result<ActivityLog, Error> {
        lifecycle::activity_log(&self.transport, &self.team, id).await
    }
}

// The transport holds the API key; only the team is printed.
impl fmt::Debug for SpikeClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpikeClient")
            .field("team", &self.team)
            .finish_non_exhaustive()
    }
}

fn build_transport(api_key: ApiKey, config: &ClientConfig) -> Result<HttpTransport, Error> {
    HttpTransport::new(
        api_key,
        config.request_timeout(),
        config.connect_timeout(),
        *config.retry(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_omits_the_api_key() {
        let client = SpikeClient::with_team(
            ApiKey::new("key-one-secret").unwrap(),
            TeamId::new("0123456789abcdef01234567").unwrap(),
            &ClientConfig::default(),
        )
        .unwrap();
        let debug = format!("{client:?}");
        assert!(!debug.contains("key-one-secret"));
        assert!(debug.contains("0123456789abcdef01234567"));
    }
}
