//! Async client for the Spike.sh incident lifecycle API.
//!
//! Scope: trigger an incident, acknowledge it, resolve it, and query its
//! state and activity. Outbound payloads carry only the fields the caller
//! sets. Status pages, subscribers, and schedule management are out of scope.
//!
//! Runtime: every async method must be polled on a Tokio 1.x runtime with
//! the IO and time drivers enabled, for example `#[tokio::main]` or
//! `tokio::runtime::Builder::enable_all`. Outside any Tokio runtime a call
//! returns `Error::NoRuntime`. On a Tokio runtime without the IO or the time
//! driver, reqwest and Tokio panic; Tokio offers no API to detect that case
//! in advance.
//!
//! # Example
//!
//! ```no_run
//! use spike_sh::{Alert, ApiKey, ClientConfig, SpikeClient, SpokenTitle, TriggerOutcome};
//!
//! # async fn page() -> Result<(), Box<dyn std::error::Error>> {
//! let key = ApiKey::new(std::env::var("SPIKE_API_KEY")?)?;
//! let client = SpikeClient::connect(key, &ClientConfig::default()).await?;
//!
//! let integrations = client.integrations().await?;
//! let integration = integrations
//!     .items()
//!     .iter()
//!     .find(|integration| integration.is_active())
//!     .ok_or("no active integration")?;
//!
//! let alert = Alert::new(SpokenTitle::new("Node seven offline")?);
//! match client.trigger(integration.token(), &alert).await? {
//!     TriggerOutcome::Created(incident) | TriggerOutcome::JoinedOpenIncident(incident) => {
//!         client.resolve(incident.id()).await?;
//!     }
//!     _ => return Err("the API accepted the request and opened no incident".into()),
//! }
//! # Ok(())
//! # }
//! ```

mod api;
mod domain;
mod lifecycle;
mod transport;

pub use api::{ClientConfig, SpikeClient};
pub use domain::{
    Activity, ActivityLog, Alert, ApiKey, Error, Escalation, IdentifierError, Incident, IncidentId,
    IncidentStatus, Integration, IntegrationList, IntegrationToken, Priority, Severity,
    SpokenTitle, SpokenTitleError, TeamId, TriggerOutcome,
};
pub use transport::RetryPolicy;
