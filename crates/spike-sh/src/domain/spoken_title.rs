//! Incident title written to be heard.
//!
//! Owns validation of the title sent when an incident is triggered. The
//! phone call reads the title through text-to-speech, so the accepted
//! alphabet excludes every character a voice would spell out. Depends on
//! nothing.

use std::fmt;
use std::str::FromStr;

const MAX_SPOKEN_TITLE_BYTES: usize = 80;

/// Reason a title was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SpokenTitleError {
    /// The input was empty.
    #[error("title is empty")]
    Empty,
    /// The input exceeded the accepted length.
    #[error("title is longer than {max_bytes} bytes")]
    TooLong {
        /// Upper bound in bytes.
        max_bytes: usize,
    },
    /// The input contained something other than ASCII letters, digits, and spaces.
    #[error("title contains a character other than a letter, digit, or space")]
    InvalidCharacter,
    /// The input began or ended with a space, or contained two in a row.
    #[error("title has a leading, trailing, or repeated space")]
    Spacing,
}

/// Incident title restricted to ASCII letters, digits, and single spaces.
///
/// Example: `Node seven offline`. Punctuation, underscores, brackets, and
/// URLs are rejected at construction, before any request is made.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpokenTitle(String);

impl SpokenTitle {
    /// Validates and wraps a title.
    pub fn new(value: impl Into<String>) -> Result<Self, SpokenTitleError> {
        let value = value.into();
        if value.is_empty() {
            return Err(SpokenTitleError::Empty);
        }
        if value.len() > MAX_SPOKEN_TITLE_BYTES {
            return Err(SpokenTitleError::TooLong {
                max_bytes: MAX_SPOKEN_TITLE_BYTES,
            });
        }
        if !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ')
        {
            return Err(SpokenTitleError::InvalidCharacter);
        }
        if value.starts_with(' ') || value.ends_with(' ') || value.contains("  ") {
            return Err(SpokenTitleError::Spacing);
        }
        Ok(Self(value))
    }

    /// The title as sent on the wire.
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl FromStr for SpokenTitle {
    type Err = SpokenTitleError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl fmt::Display for SpokenTitle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_words_and_digits() {
        let title = SpokenTitle::new("Node 7 offline").unwrap();
        assert_eq!(title.as_str(), "Node 7 offline");
    }

    #[test]
    fn rejects_characters_a_voice_spells_out() {
        for input in [
            "#24 server",
            "node_7",
            "[FIRING:1]",
            "db-primary",
            "https://example.invalid",
            "cpu > 90%",
            "line\nbreak",
            "caf\u{e9} down",
        ] {
            assert_eq!(
                SpokenTitle::new(input),
                Err(SpokenTitleError::InvalidCharacter),
                "{input:?}"
            );
        }
    }

    #[test]
    fn rejects_empty_oversized_and_misplaced_spaces() {
        assert_eq!(SpokenTitle::new(""), Err(SpokenTitleError::Empty));
        assert_eq!(
            SpokenTitle::new("a".repeat(MAX_SPOKEN_TITLE_BYTES + 1)),
            Err(SpokenTitleError::TooLong {
                max_bytes: MAX_SPOKEN_TITLE_BYTES
            })
        );
        for input in [" node", "node ", "node  seven"] {
            assert_eq!(
                SpokenTitle::new(input),
                Err(SpokenTitleError::Spacing),
                "{input:?}"
            );
        }
    }
}
