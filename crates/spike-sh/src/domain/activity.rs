//! Activity log entry of an incident.
//!
//! Owns the subset of an activity record this crate uses: what happened,
//! when, to which member, and the alert state. Of the member profile the API
//! embeds (name, email, phone), only the member id is kept. Depends on
//! nothing.

const ALERT_PARENT: &str = "alert";

/// One entry of an incident's activity log.
///
/// The API describes an entry with a `parent` / `child` pair. Pairs observed
/// on the live API: `incident/created`, `incident/alert-delay`,
/// `alert/phone`, `incident/escalate`, `incident/escalation-repeated`,
/// `incident/resolve`. The vendor documentation lists no closed set, so both
/// values are exposed as strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    parent: String,
    child: String,
    alert_status: Option<String>,
    member_id: Option<String>,
    created_at: String,
}

impl Activity {
    /// Entry from its decoded parts.
    pub(crate) const fn new(
        parent: String,
        child: String,
        alert_status: Option<String>,
        member_id: Option<String>,
        created_at: String,
    ) -> Self {
        Self {
            parent,
            child,
            alert_status,
            member_id,
            created_at,
        }
    }

    /// Subject of the entry: `incident` or `alert`.
    pub const fn parent(&self) -> &str {
        self.parent.as_str()
    }

    /// What happened to the subject, for example `created` or `phone`.
    pub const fn child(&self) -> &str {
        self.child.as_str()
    }

    /// Notification channel when the entry records an alert to a member.
    pub fn alert_channel(&self) -> Option<&str> {
        (self.parent == ALERT_PARENT).then_some(self.child.as_str())
    }

    /// Alert state as reported by the API. `sent` is the only value observed.
    pub fn alert_status(&self) -> Option<&str> {
        self.alert_status.as_deref()
    }

    /// Identifier of the member the entry concerns.
    pub fn member_id(&self) -> Option<&str> {
        self.member_id.as_deref()
    }

    /// Time of the entry, RFC 3339 in UTC with millisecond precision.
    pub const fn created_at(&self) -> &str {
        self.created_at.as_str()
    }
}

/// Activity log of one incident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityLog {
    entries: Vec<Activity>,
    skipped: usize,
    truncated: bool,
}

impl ActivityLog {
    /// Log from the decoded entries, the count of entries that did not
    /// decode, and the API's `hasMore` flag.
    pub(crate) const fn new(entries: Vec<Activity>, skipped: usize, truncated: bool) -> Self {
        Self {
            entries,
            skipped,
            truncated,
        }
    }

    /// Entries that decoded, oldest first.
    pub fn entries(&self) -> &[Activity] {
        &self.entries
    }

    /// Number of entries in the response that did not decode and are not in
    /// [`entries`](Self::entries).
    pub const fn skipped(&self) -> usize {
        self.skipped
    }

    /// True when the API holds more entries than this response carries.
    pub const fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Entries that record an alert sent to a member.
    pub fn alerts(&self) -> impl Iterator<Item = &Activity> {
        self.entries
            .iter()
            .filter(|entry| entry.alert_channel().is_some())
    }
}
