//! Alert to raise.
//!
//! Owns the complete set of caller-supplied data that leaves the process
//! when an incident is triggered: a title and, optionally, a priority and a
//! severity. Depends on `spoken_title`, `priority`, `severity`.

use super::priority::Priority;
use super::severity::Severity;
use super::spoken_title::SpokenTitle;

/// What to tell the responder.
///
/// There is no free-form body or metadata field: nothing beyond these three
/// values is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    title: SpokenTitle,
    priority: Option<Priority>,
    severity: Option<Severity>,
}

impl Alert {
    /// An alert with a title and neither priority nor severity.
    pub const fn new(title: SpokenTitle) -> Self {
        Self {
            title,
            priority: None,
            severity: None,
        }
    }

    /// Sets the priority.
    #[must_use]
    pub const fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = Some(priority);
        self
    }

    /// Sets the severity.
    #[must_use]
    pub const fn with_severity(mut self, severity: Severity) -> Self {
        self.severity = Some(severity);
        self
    }

    /// Title read to the responder.
    pub const fn title(&self) -> &SpokenTitle {
        &self.title
    }

    /// Priority, when set.
    pub const fn priority(&self) -> Option<Priority> {
        self.priority
    }

    /// Severity, when set.
    pub const fn severity(&self) -> Option<Severity> {
        self.severity
    }
}
