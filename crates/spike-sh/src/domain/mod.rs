//! Domain types: identifiers, credentials, incident state, and the transport boundary.
//!
//! Performs no I/O and imports nothing from the other areas.

mod activity;
mod alert;
mod api_error;
mod api_key;
mod api_request;
mod escalation;
mod identifier_error;
mod incident;
mod incident_id;
mod incident_status;
mod integration;
mod integration_list;
mod integration_token;
mod priority;
mod severity;
mod spoken_title;
mod team_id;
mod transport;
mod trigger_outcome;

pub use activity::{Activity, ActivityLog};
pub use alert::Alert;
pub use api_error::Error;
pub use api_key::ApiKey;
pub use api_request::{ApiRequest, HttpMethod};
pub use escalation::Escalation;
pub use identifier_error::IdentifierError;
pub use incident::Incident;
pub use incident_id::IncidentId;
pub use incident_status::IncidentStatus;
pub use integration::Integration;
pub use integration_list::IntegrationList;
pub use integration_token::IntegrationToken;
pub use priority::Priority;
pub use severity::Severity;
pub use spoken_title::{SpokenTitle, SpokenTitleError};
pub use team_id::TeamId;
pub use transport::{ResponseBody, Transport};
pub use trigger_outcome::TriggerOutcome;
