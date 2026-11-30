//! Escalation progress of an incident.
//!
//! Owns the used subset of the API's `ongoingEscalation` object: whether the
//! policy is still running and when its next step is due. The responders of
//! the current step are not kept. Depends on nothing.

/// Where the escalation policy of an incident stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Escalation {
    status: Option<String>,
    next_step_at_unix_ms: Option<u64>,
    repeat_count: Option<u32>,
}

impl Escalation {
    /// Escalation state from its decoded parts.
    pub(crate) const fn new(
        status: Option<String>,
        next_step_at_unix_ms: Option<u64>,
        repeat_count: Option<u32>,
    ) -> Self {
        Self {
            status,
            next_step_at_unix_ms,
            repeat_count,
        }
    }

    /// State reported by the API. Observed values: `delayed`, `resumed`,
    /// `paused`, `ended`.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Time the next alert step is due, in milliseconds since the Unix epoch.
    ///
    /// No alert is sent between now and this time. `None` once the
    /// escalation has ended.
    pub const fn next_step_at_unix_ms(&self) -> Option<u64> {
        self.next_step_at_unix_ms
    }

    /// Number of times the policy has restarted from its first step.
    pub const fn repeat_count(&self) -> Option<u32> {
        self.repeat_count
    }
}
