//! Result of triggering an alert.
//!
//! Owns the three outcomes the API reports for an accepted trigger request.
//! Depends on `incident`.

use super::incident::Incident;

/// What the API did with an accepted trigger request.
///
/// `NotCreated` means nobody is paged; discarding the outcome discards that
/// signal, so the type is `#[must_use]`. Outcomes the vendor adds later
/// become new variants, so matches need a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "`NotCreated` means no responder is paged"]
#[non_exhaustive]
pub enum TriggerOutcome {
    /// A new incident was opened; escalation starts.
    Created(Incident),
    /// An open incident with the same title exists on the integration; the
    /// event was attached to it and no new escalation starts.
    JoinedOpenIncident(Incident),
    /// The API accepted the request and opened no incident.
    ///
    /// Reported only when the response carries no incident and does carry
    /// the API's `isSuppressed` flag.
    NotCreated {
        /// Value of the API's `isSuppressed` flag.
        suppressed: bool,
    },
}

impl TriggerOutcome {
    /// The incident the alert belongs to, when there is one.
    pub const fn incident(&self) -> Option<&Incident> {
        match self {
            Self::Created(incident) | Self::JoinedOpenIncident(incident) => Some(incident),
            Self::NotCreated { .. } => None,
        }
    }
}
