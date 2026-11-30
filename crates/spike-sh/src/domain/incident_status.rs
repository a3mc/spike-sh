//! Incident status.
//!
//! Owns the mapping between lifecycle states and the three wire values the
//! API uses. Depends on nothing.

/// Lifecycle state of an incident.
///
/// An unknown wire value fails decoding: a state this client does not
/// understand must surface as an error, not be mapped to a guess. A state the
/// vendor adds later becomes a new variant, so matches need a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IncidentStatus {
    /// Created and not yet acknowledged. Wire value `NACK`.
    Triggered,
    /// A responder has acknowledged it. Wire value `ACK`.
    Acknowledged,
    /// Closed. Wire value `RES`.
    Resolved,
}

const ALL: [IncidentStatus; 3] = [
    IncidentStatus::Triggered,
    IncidentStatus::Acknowledged,
    IncidentStatus::Resolved,
];

impl IncidentStatus {
    /// The value the API sends and accepts.
    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::Triggered => "NACK",
            Self::Acknowledged => "ACK",
            Self::Resolved => "RES",
        }
    }

    /// True while the incident is triggered or acknowledged.
    pub const fn is_open(self) -> bool {
        !matches!(self, Self::Resolved)
    }

    /// The state with wire value `value`; `None` for any other value.
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        ALL.into_iter().find(|status| status.as_wire() == value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_values_round_trip() {
        for status in ALL {
            assert_eq!(IncidentStatus::from_wire(status.as_wire()), Some(status));
        }
        assert_eq!(IncidentStatus::from_wire("triggered"), None);
    }

    #[test]
    fn only_resolved_is_closed() {
        assert!(IncidentStatus::Triggered.is_open());
        assert!(IncidentStatus::Acknowledged.is_open());
        assert!(!IncidentStatus::Resolved.is_open());
    }
}
