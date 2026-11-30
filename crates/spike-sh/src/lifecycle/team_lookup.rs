//! Team discovery.
//!
//! Owns `GET /teams/get-all-teams` and the rule that picks the team when the
//! caller names none: the key must see exactly one. Only the team `_id` is
//! decoded; the team name is not. Depends on `domain`, `json_body`, and
//! `wire`.

use serde::Deserialize;

use super::json_body;
use super::wire::team_id;
use crate::domain::{ApiRequest, Error, TeamId, Transport};

const TEAMS_PATH: &str = "/teams/get-all-teams";

#[derive(Deserialize)]
struct TeamsResponse {
    teams: Vec<TeamRecord>,
}

#[derive(Deserialize)]
struct TeamRecord {
    #[serde(rename = "_id", deserialize_with = "team_id")]
    id: TeamId,
}

/// The one team the key gives access to.
///
/// With zero or several teams the choice is the caller's:
/// `Error::AmbiguousTeam` is returned and no team is guessed.
pub async fn sole_team<T: Transport>(transport: &T) -> Result<TeamId, Error> {
    let body = transport.send(ApiRequest::get(TEAMS_PATH)).await?;
    let response: TeamsResponse = json_body::decode(&body)?;
    let count = response.teams.len();
    match <[TeamRecord; 1]>::try_from(response.teams) {
        Ok([team]) => Ok(team.id),
        Err(_) => Err(Error::AmbiguousTeam { count }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::recorded_transport::RecordedTransport;
    use super::*;

    #[tokio::test]
    async fn single_team_is_selected() {
        let transport = RecordedTransport::replying(
            r#"{"teams":[{"_id":"0123456789abcdef01234567","name":"dropped","defaultTeam":true}]}"#,
        );
        let team = sole_team(&transport).await.unwrap();
        assert_eq!(team.as_str(), "0123456789abcdef01234567");
        let request = transport.only_request();
        assert_eq!(request.path(), "/teams/get-all-teams");
        assert!(request.team().is_none());
    }

    #[tokio::test]
    async fn zero_or_several_teams_are_ambiguous() {
        for (reply, count) in [
            (r#"{"teams":[]}"#, 0),
            (
                r#"{"teams":[{"_id":"0123456789abcdef01234567"},{"_id":"0123456789abcdef01234568"}]}"#,
                2,
            ),
        ] {
            let transport = RecordedTransport::replying(reply);
            assert_eq!(
                sole_team(&transport).await,
                Err(Error::AmbiguousTeam { count })
            );
        }
    }
}
