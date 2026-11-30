//! Incident priority.
//!
//! Owns the `p1`..`p5` wire encoding. Depends on nothing.

/// Priority of an incident; `P1` is the most urgent.
///
/// A level the vendor adds later becomes a new variant, so matches need a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Priority {
    /// Wire value `p1`.
    P1,
    /// Wire value `p2`.
    P2,
    /// Wire value `p3`.
    P3,
    /// Wire value `p4`.
    P4,
    /// Wire value `p5`.
    P5,
}

const ALL: [Priority; 5] = [
    Priority::P1,
    Priority::P2,
    Priority::P3,
    Priority::P4,
    Priority::P5,
];

impl Priority {
    /// The value the API sends and accepts.
    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::P1 => "p1",
            Self::P2 => "p2",
            Self::P3 => "p3",
            Self::P4 => "p4",
            Self::P5 => "p5",
        }
    }

    /// The priority with wire value `value`; `None` for any other value.
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        ALL.into_iter().find(|priority| priority.as_wire() == value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_values_are_lowercase_and_round_trip() {
        assert_eq!(Priority::P1.as_wire(), "p1");
        for priority in ALL {
            assert_eq!(Priority::from_wire(priority.as_wire()), Some(priority));
        }
        assert_eq!(Priority::from_wire("p6"), None);
        assert_eq!(Priority::from_wire("P1"), None);
    }
}
