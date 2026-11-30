//! Integration listing of a team.
//!
//! Owns the result of `GET /integrations`: the integrations that decoded,
//! how many did not, and whether the API reports more integrations than the
//! response lists. Depends on `integration`.

use super::integration::Integration;

/// Integrations returned by one listing request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationList {
    items: Vec<Integration>,
    skipped: usize,
    total: Option<usize>,
}

impl IntegrationList {
    /// Listing from the decoded entries, the count of entries that did not
    /// decode, and the API's `totalIntegrations`.
    pub(crate) const fn new(items: Vec<Integration>, skipped: usize, total: Option<usize>) -> Self {
        Self {
            items,
            skipped,
            total,
        }
    }

    /// Integrations that decoded, in response order.
    pub fn items(&self) -> &[Integration] {
        &self.items
    }

    /// Number of listed integrations that did not decode and are not in
    /// [`items`](Self::items).
    ///
    /// A skipped entry can be the integration the caller is looking for.
    pub const fn skipped(&self) -> usize {
        self.skipped
    }

    /// True when the API's `totalIntegrations` exceeds the number of listed
    /// entries, skipped ones included.
    ///
    /// `false` when the response carries no readable total.
    pub fn is_truncated(&self) -> bool {
        let listed = self.items.len().saturating_add(self.skipped);
        self.total.is_some_and(|total| total > listed)
    }
}
