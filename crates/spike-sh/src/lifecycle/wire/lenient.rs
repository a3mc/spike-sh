//! Tolerant decoding of response fields and list elements.
//!
//! Owns the rule that a field value this crate does not recognise decodes to
//! `None`, and that a list element which does not decode is counted and left
//! out, instead of failing the whole response. Must not be applied to the
//! fields an operation's result depends on (`counterId`, `status`), and must
//! not drop an element without counting it. Depends on nothing.

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

/// A value of type `T`, or any other JSON value.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Lenient<T> {
    /// The value decoded as `T`.
    Known(T),
    /// The value had another shape; its content is dropped.
    Unrecognised(IgnoredAny),
}

impl<T> Lenient<T> {
    /// The decoded value, or `None` when the value had another shape.
    pub fn into_known(self) -> Option<T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unrecognised(_) => None,
        }
    }
}

/// Decodes an optional field, mapping `null` and unrecognised values to `None`.
pub fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Lenient::<T>::deserialize(deserializer)?.into_known())
}

/// JSON array decoded element by element.
///
/// Elements that do not decode as `T` are dropped and counted in `skipped`.
pub struct DecodedList<T> {
    items: Vec<T>,
    skipped: usize,
}

impl<T> DecodedList<T> {
    /// Elements that decoded, in response order, each converted by `convert`,
    /// and the number of elements that did not decode.
    pub fn into_parts<U>(self, convert: impl FnMut(T) -> U) -> (Vec<U>, usize) {
        (self.items.into_iter().map(convert).collect(), self.skipped)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for DecodedList<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let elements = Vec::<Lenient<T>>::deserialize(deserializer)?;
        let listed = elements.len();
        let items: Vec<T> = elements
            .into_iter()
            .filter_map(Lenient::into_known)
            .collect();
        Ok(Self {
            skipped: listed.saturating_sub(items.len()),
            items,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Probe {
        #[serde(default, deserialize_with = "lenient")]
        value: Option<u8>,
    }

    #[test]
    fn null_and_unrecognised_values_are_none() {
        for json in [
            r#"{"value":null}"#,
            r#"{"value":"x"}"#,
            r#"{"value":300}"#,
            "{}",
        ] {
            let probe: Probe = serde_json::from_str(json).unwrap();
            assert_eq!(probe.value, None, "{json}");
        }
        let probe: Probe = serde_json::from_str(r#"{"value":7}"#).unwrap();
        assert_eq!(probe.value, Some(7));
    }

    #[test]
    fn list_keeps_decoded_elements_and_counts_the_rest() {
        let list: DecodedList<u8> = serde_json::from_str(r#"[1,"x",null,2,300,{}]"#).unwrap();
        assert_eq!(list.into_parts(|item| item), (vec![1, 2], 4));
        let empty: DecodedList<u8> = serde_json::from_str("[]").unwrap();
        assert_eq!(empty.into_parts(|item| item), (Vec::new(), 0));
        assert!(serde_json::from_str::<DecodedList<u8>>("{}").is_err());
    }
}
