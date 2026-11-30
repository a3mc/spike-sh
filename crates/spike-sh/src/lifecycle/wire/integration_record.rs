//! Wire form of the API's integration object.
//!
//! Reads `token`, `customName`, `disabled`, and `archive`; `token` must be a
//! valid integration token. Depends on `domain` and `value_decoder`.

use serde::Deserialize;

use super::value_decoder::integration_token;
use crate::domain::{Integration, IntegrationToken};

#[derive(Deserialize)]
pub struct IntegrationRecord {
    #[serde(deserialize_with = "integration_token")]
    token: IntegrationToken,
    #[serde(rename = "customName")]
    name: Option<String>,
    #[serde(default)]
    disabled: bool,
    #[serde(rename = "archive", default)]
    archived: bool,
}

impl IntegrationRecord {
    /// The domain value.
    pub fn into_integration(self) -> Integration {
        Integration::new(self.token, self.name, self.disabled, self.archived)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Integration {
        serde_json::from_str::<IntegrationRecord>(json)
            .unwrap()
            .into_integration()
    }

    #[test]
    fn decodes_the_used_subset_and_redacts_the_token() {
        let integration = parse(
            r#"{"_id":"0123456789abcdef01234567","customName":"Critical alert",
            "name":"Webhook","token":"0000aaaa1111bbbb2222","disabled":false,"archive":false,
            "createdBy":"0123456789abcdef0123456a"}"#,
        );
        assert_eq!(integration.name(), Some("Critical alert"));
        assert!(integration.is_active());
        assert_eq!(integration.token().expose(), "0000aaaa1111bbbb2222");
        assert!(!format!("{integration:?}").contains("0000aaaa1111bbbb2222"));
    }

    #[test]
    fn disabled_or_archived_is_not_active() {
        assert!(!parse(r#"{"token":"abc","disabled":true}"#).is_active());
        assert!(!parse(r#"{"token":"abc","archive":true}"#).is_active());
    }

    #[test]
    fn missing_or_invalid_token_fails() {
        for json in [
            r#"{"customName":"Chat"}"#,
            r#"{"token":null}"#,
            r#"{"token":"a.b"}"#,
        ] {
            assert!(
                serde_json::from_str::<IntegrationRecord>(json).is_err(),
                "{json}"
            );
        }
    }
}
