//! Incident lifecycle operations: trigger, acknowledge, resolve, queries, and account lookups.
//!
//! Builds request descriptions and decodes responses. Knows nothing about
//! HTTP, headers, or sockets. Depends on `domain`.

mod incident_action;
mod incident_query;
mod incident_ref;
mod incident_trigger;
mod integration_lookup;
mod json_body;
#[cfg(test)]
mod recorded_transport;
mod team_lookup;
mod wire;

pub use incident_action::{acknowledge, resolve};
pub use incident_query::{activity_log, incident};
pub use incident_trigger::trigger;
pub use integration_lookup::integrations;
pub use team_lookup::sole_team;
