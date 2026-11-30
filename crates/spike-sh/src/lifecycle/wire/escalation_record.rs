//! Wire form of an incident's `ongoingEscalation` object.
//!
//! Reads `status` and `cursor.next` / `cursor.repeat`; the responders of the
//! current step (`cursor.currentEscalation`) are not decoded. Depends on
//! `domain`.

use serde::Deserialize;

use crate::domain::Escalation;

#[derive(Deserialize)]
pub struct EscalationRecord {
    status: Option<String>,
    cursor: Option<CursorRecord>,
}

#[derive(Deserialize)]
struct CursorRecord {
    next: Option<u64>,
    repeat: Option<u32>,
}

impl EscalationRecord {
    /// The domain value.
    pub fn into_escalation(self) -> Escalation {
        let (next, repeat) = self
            .cursor
            .map_or((None, None), |cursor| (cursor.next, cursor.repeat));
        Escalation::new(self.status, next, repeat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Escalation {
        serde_json::from_str::<EscalationRecord>(json)
            .unwrap()
            .into_escalation()
    }

    #[test]
    fn decodes_a_running_escalation_without_responder_data() {
        let escalation = parse(
            r#"{"status":"resumed","cursor":{"nextLevel":0,"currentLevel":1,"repeat":1,
            "next":1767261840000,
            "currentEscalation":[{"via":"sms","user":{"id":"0123456789abcdef01234567"}}]}}"#,
        );
        assert_eq!(escalation.status(), Some("resumed"));
        assert_eq!(escalation.next_step_at_unix_ms(), Some(1_767_261_840_000));
        assert_eq!(escalation.repeat_count(), Some(1));
        assert!(!format!("{escalation:?}").contains("0123456789abcdef01234567"));
    }

    #[test]
    fn ended_escalation_has_no_next_step() {
        let escalation = parse(r#"{"status":"ended","cursor":{"next":null,"repeat":null}}"#);
        assert_eq!(escalation.status(), Some("ended"));
        assert_eq!(escalation.next_step_at_unix_ms(), None);
        assert_eq!(escalation.repeat_count(), None);
        assert_eq!(parse("{}").next_step_at_unix_ms(), None);
    }
}
