//! Incident severity.
//!
//! Owns the `sev1`..`sev3` wire encoding. Depends on nothing.

/// Severity of an incident; `Sev1` is the most severe.
///
/// A level the vendor adds later becomes a new variant, so matches need a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Severity {
    /// Wire value `sev1`.
    Sev1,
    /// Wire value `sev2`.
    Sev2,
    /// Wire value `sev3`.
    Sev3,
}

const ALL: [Severity; 3] = [Severity::Sev1, Severity::Sev2, Severity::Sev3];

impl Severity {
    /// The value the API sends and accepts.
    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::Sev1 => "sev1",
            Self::Sev2 => "sev2",
            Self::Sev3 => "sev3",
        }
    }

    /// The severity with wire value `value`; `None` for any other value.
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        ALL.into_iter().find(|severity| severity.as_wire() == value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_values_are_lowercase_and_round_trip() {
        assert_eq!(Severity::Sev1.as_wire(), "sev1");
        for severity in ALL {
            assert_eq!(Severity::from_wire(severity.as_wire()), Some(severity));
        }
        assert_eq!(Severity::from_wire("sev4"), None);
        assert_eq!(Severity::from_wire("SEV1"), None);
    }
}
