//! Integration configured in the account.
//!
//! Owns the used subset of the API's integration object: the token that
//! addresses it and the state that decides whether an alert sent to it
//! pages anyone. Depends on `integration_token`.

use super::integration_token::IntegrationToken;

/// One integration of a team.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Integration {
    token: IntegrationToken,
    name: Option<String>,
    disabled: bool,
    archived: bool,
}

impl Integration {
    /// Integration from its decoded parts.
    pub(crate) const fn new(
        token: IntegrationToken,
        name: Option<String>,
        disabled: bool,
        archived: bool,
    ) -> Self {
        Self {
            token,
            name,
            disabled,
            archived,
        }
    }

    /// Token to pass when triggering an alert on this integration.
    pub const fn token(&self) -> &IntegrationToken {
        &self.token
    }

    /// Name given in the dashboard. The phone call reads this name aloud
    /// before the incident title.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// True when the integration accepts alerts: neither disabled nor archived.
    pub const fn is_active(&self) -> bool {
        !self.disabled && !self.archived
    }
}
