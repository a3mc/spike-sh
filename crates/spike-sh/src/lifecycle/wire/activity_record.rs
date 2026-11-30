//! Wire form of the activity-log response.
//!
//! Reads `activities` element by element, counting entries that do not
//! decode, and `hasMore`. Of the member object the API embeds in `user`,
//! only `_id` is read; name, email, and phone are not decoded. Depends on
//! `domain` and `lenient`.

use serde::{Deserialize, Deserializer};

use super::lenient::DecodedList;
use crate::domain::{Activity, ActivityLog};

#[derive(Deserialize)]
pub struct ActivityLogRecord {
    activities: DecodedList<ActivityRecord>,
    #[serde(rename = "hasMore")]
    has_more: Option<bool>,
}

#[derive(Deserialize)]
struct ActivityRecord {
    action: ActionRecord,
    #[serde(rename = "alertStatus")]
    alert_status: Option<String>,
    #[serde(rename = "user", default, deserialize_with = "member_id")]
    member_id: Option<String>,
    #[serde(rename = "createdAt")]
    created_at: String,
}

#[derive(Deserialize)]
struct ActionRecord {
    parent: String,
    child: String,
}

#[derive(Deserialize)]
struct MemberRef {
    #[serde(rename = "_id")]
    id: String,
}

/// The `user` value: a populated member object or the bare member id.
#[derive(Deserialize)]
#[serde(untagged)]
enum Member {
    Populated(MemberRef),
    Id(String),
}

impl ActivityLogRecord {
    /// The domain value.
    pub fn into_log(self) -> ActivityLog {
        let (entries, skipped) = self.activities.into_parts(ActivityRecord::into_activity);
        ActivityLog::new(entries, skipped, self.has_more == Some(true))
    }
}

impl ActivityRecord {
    fn into_activity(self) -> Activity {
        Activity::new(
            self.action.parent,
            self.action.child,
            self.alert_status,
            self.member_id,
            self.created_at,
        )
    }
}

fn member_id<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(
        Option::<Member>::deserialize(deserializer)?.map(|member| match member {
            Member::Populated(member) => member.id,
            Member::Id(id) => id,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE_ALERT: &str = r#"{
        "_id": "0123456789abcdef01234569",
        "autoResolve": false,
        "oncalls": [],
        "action": { "parent": "alert", "child": "phone" },
        "user": {
            "_id": "0123456789abcdef0123456a",
            "email": "responder@example.invalid",
            "firstName": "Alex",
            "lastName": "Example",
            "phone": "+10000000000",
            "role": "admin"
        },
        "alertStatus": "sent",
        "team": "0123456789abcdef01234567",
        "createdAt": "2026-01-01T10:01:02.167Z",
        "updatedAt": "2026-01-01T10:01:02.427Z"
    }"#;

    fn activity(json: &str) -> Activity {
        serde_json::from_str::<ActivityRecord>(json)
            .unwrap()
            .into_activity()
    }

    fn log(json: &str) -> ActivityLog {
        serde_json::from_str::<ActivityLogRecord>(json)
            .unwrap()
            .into_log()
    }

    #[test]
    fn decodes_a_phone_alert() {
        let activity = activity(PHONE_ALERT);
        assert_eq!(activity.parent(), "alert");
        assert_eq!(activity.alert_channel(), Some("phone"));
        assert_eq!(activity.alert_status(), Some("sent"));
        assert_eq!(activity.member_id(), Some("0123456789abcdef0123456a"));
        assert_eq!(activity.created_at(), "2026-01-01T10:01:02.167Z");
    }

    #[test]
    fn member_contact_data_is_dropped() {
        let debug = format!("{:?}", activity(PHONE_ALERT));
        for dropped in [
            "responder@example.invalid",
            "+10000000000",
            "Alex",
            "Example",
        ] {
            assert!(!debug.contains(dropped), "{dropped}");
        }
    }

    #[test]
    fn decodes_an_entry_without_member_or_alert_state() {
        for json in [
            r#"{"action":{"parent":"incident","child":"created"},
            "createdAt":"2026-01-01T10:00:47.728Z"}"#,
            r#"{"action":{"parent":"incident","child":"created"},
            "user":null,"alertStatus":null,"createdAt":"2026-01-01T10:00:47.728Z"}"#,
        ] {
            let activity = activity(json);
            assert_eq!(activity.child(), "created");
            assert_eq!(activity.alert_channel(), None);
            assert_eq!(activity.alert_status(), None);
            assert_eq!(activity.member_id(), None);
        }
    }

    #[test]
    fn log_exposes_alert_entries() {
        let log = log(&format!(
            r#"{{"incident":{{"counterId":"ops-1"}},"activities":[
                {{"action":{{"parent":"incident","child":"created"}},"createdAt":"2026-01-01T10:00:47.728Z"}},
                {PHONE_ALERT}],"total":2,"hasMore":false,"nextCursor":null}}"#
        ));
        assert_eq!(log.entries().len(), 2);
        assert!(!log.is_truncated());
        let channels: Vec<_> = log.alerts().filter_map(Activity::alert_channel).collect();
        assert_eq!(channels, ["phone"]);
    }

    #[test]
    fn has_more_marks_the_log_truncated() {
        assert!(log(r#"{"activities":[],"hasMore":true}"#).is_truncated());
        assert!(!log(r#"{"activities":[]}"#).is_truncated());
    }

    #[test]
    fn member_given_as_a_bare_id_is_kept() {
        let activity = activity(
            r#"{"action":{"parent":"alert","child":"phone"},
            "user":"0123456789abcdef0123456a","createdAt":"2026-01-01T10:01:02.167Z"}"#,
        );
        assert_eq!(activity.member_id(), Some("0123456789abcdef0123456a"));
    }

    #[test]
    fn one_unreadable_entry_does_not_hide_the_others() {
        let log = log(&format!(
            r#"{{"activities":[{PHONE_ALERT},
                {{"action":{{"parent":"incident","child":null}},"createdAt":"2026-01-01T10:00:47.728Z"}},
                {{"action":{{"parent":"incident","child":"created"}}}}],"hasMore":null}}"#
        ));
        assert_eq!(log.entries().len(), 1);
        assert_eq!(log.entries()[0].alert_channel(), Some("phone"));
        assert_eq!(log.skipped(), 2);
        assert!(!log.is_truncated());
    }

    #[test]
    fn log_without_the_list_or_with_an_invalid_flag_fails() {
        for json in [r#"{"hasMore":false}"#, r#"{"activities":[],"hasMore":"x"}"#] {
            assert!(
                serde_json::from_str::<ActivityLogRecord>(json).is_err(),
                "{json}"
            );
        }
    }
}
