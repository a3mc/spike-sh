//! Incident record as returned by the API.
//!
//! Owns the subset of the response object this crate uses. Decoding lives
//! in `lifecycle::wire`; this type has no decoding rules of its own.
//! Depends on `escalation`, `incident_id`, `incident_status`, `priority`,
//! `severity`.

use super::escalation::Escalation;
use super::incident_id::IncidentId;
use super::incident_status::IncidentStatus;
use super::priority::Priority;
use super::severity::Severity;

/// One incident.
///
/// `id` and `status` are always present: a response without them fails to
/// decode. The remaining fields are `None` when the API omits them or sends
/// a value this crate does not recognise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incident {
    id: IncidentId,
    status: IncidentStatus,
    title: Option<String>,
    priority: Option<Priority>,
    severity: Option<Severity>,
    created_at: Option<String>,
    updated_at: Option<String>,
    escalation: Option<Escalation>,
}

impl Incident {
    /// An incident with identifier and status and no optional field.
    pub(crate) const fn new(id: IncidentId, status: IncidentStatus) -> Self {
        Self {
            id,
            status,
            title: None,
            priority: None,
            severity: None,
            created_at: None,
            updated_at: None,
            escalation: None,
        }
    }

    /// Sets the title.
    pub(crate) fn with_title(mut self, title: Option<String>) -> Self {
        self.title = title;
        self
    }

    /// Sets priority and severity.
    pub(crate) const fn with_ranking(
        mut self,
        priority: Option<Priority>,
        severity: Option<Severity>,
    ) -> Self {
        self.priority = priority;
        self.severity = severity;
        self
    }

    /// Sets creation and last-change times.
    pub(crate) fn with_times(
        mut self,
        created_at: Option<String>,
        updated_at: Option<String>,
    ) -> Self {
        self.created_at = created_at;
        self.updated_at = updated_at;
        self
    }

    /// Sets the escalation progress.
    pub(crate) fn with_escalation(mut self, escalation: Option<Escalation>) -> Self {
        self.escalation = escalation;
        self
    }

    /// Counter-form identifier, for example `ops-116`.
    pub const fn id(&self) -> &IncidentId {
        &self.id
    }

    /// Current lifecycle state.
    pub const fn status(&self) -> IncidentStatus {
        self.status
    }

    /// Title as stored by Spike.sh.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// Priority, when one is set.
    pub const fn priority(&self) -> Option<Priority> {
        self.priority
    }

    /// Severity, when one is set.
    pub const fn severity(&self) -> Option<Severity> {
        self.severity
    }

    /// Creation time, RFC 3339 in UTC with millisecond precision.
    pub fn created_at(&self) -> Option<&str> {
        self.created_at.as_deref()
    }

    /// Time of the last change, RFC 3339 in UTC with millisecond precision.
    ///
    /// The API's per-status timestamps (`NACK_at`, `RES_at`) are rounded down
    /// to the minute and are not exposed; exact transition times come from
    /// the activity log.
    pub fn updated_at(&self) -> Option<&str> {
        self.updated_at.as_deref()
    }

    /// Escalation progress, when the response carries it.
    pub const fn escalation(&self) -> Option<&Escalation> {
        self.escalation.as_ref()
    }
}
