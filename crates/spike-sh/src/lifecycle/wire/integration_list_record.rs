//! Wire form of the `GET /integrations` response.
//!
//! Reads `integrations` element by element, counting entries that do not
//! decode, and `totalIntegrations` leniently. Depends on `domain`,
//! `integration_record`, and `lenient`.

use serde::Deserialize;

use super::integration_record::IntegrationRecord;
use super::lenient::{DecodedList, lenient};
use crate::domain::IntegrationList;

#[derive(Deserialize)]
pub struct IntegrationListRecord {
    integrations: DecodedList<IntegrationRecord>,
    #[serde(rename = "totalIntegrations", default, deserialize_with = "lenient")]
    total: Option<usize>,
}

impl IntegrationListRecord {
    /// The domain value.
    pub fn into_list(self) -> IntegrationList {
        let (items, skipped) = self
            .integrations
            .into_parts(IntegrationRecord::into_integration);
        IntegrationList::new(items, skipped, self.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> IntegrationList {
        serde_json::from_str::<IntegrationListRecord>(json)
            .unwrap()
            .into_list()
    }

    #[test]
    fn unreadable_entries_are_counted() {
        let list = parse(
            r#"{"totalIntegrations":4,"integrations":[{"token":"0000aaaa1111bbbb"},
                {"token":null,"customName":"Email"},{"customName":"Chat"},{"token":"a.b"}]}"#,
        );
        assert_eq!(list.items().len(), 1);
        assert_eq!(list.items()[0].token().expose(), "0000aaaa1111bbbb");
        assert_eq!(list.skipped(), 3);
        assert!(!list.is_truncated());
    }

    #[test]
    fn total_above_the_listed_count_is_truncated() {
        assert!(
            parse(r#"{"totalIntegrations":2,"integrations":[{"token":"abc"}]}"#).is_truncated()
        );
        assert!(
            !parse(r#"{"totalIntegrations":1,"integrations":[{"token":"abc"}]}"#).is_truncated()
        );
        assert!(!parse(r#"{"integrations":[{"token":"abc"}]}"#).is_truncated());
        assert!(!parse(r#"{"totalIntegrations":null,"integrations":[]}"#).is_truncated());
        assert!(!parse(r#"{"totalIntegrations":"x","integrations":[]}"#).is_truncated());
    }

    #[test]
    fn response_without_the_list_fails() {
        let missing = r#"{"totalIntegrations":1}"#;
        assert!(serde_json::from_str::<IntegrationListRecord>(missing).is_err());
    }
}
