use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

const MAX_MESSAGE_CHARS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MessageKind {
    UserText,
    SystemEvent,
    EscalationAlert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertChannel {
    InApp,
    ResendEmail,
    SendSmsMn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EscalationPlan {
    pub event_type: String,
    pub channels: Vec<AlertChannel>,
    pub recipient_roles: Vec<String>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MessageError {
    #[error("message is empty")]
    Empty,
    #[error("message exceeds 2000 Unicode scalar values")]
    TooLong,
    #[error("unsupported escalation event")]
    UnsupportedEvent,
}

pub fn normalize_body(input: &str) -> Result<String, MessageError> {
    let normalized: String = input.trim().nfc().collect();
    if normalized.is_empty() {
        return Err(MessageError::Empty);
    }
    if normalized.chars().count() > MAX_MESSAGE_CHARS {
        return Err(MessageError::TooLong);
    }
    Ok(normalized)
}

pub fn escalation_plan(event_type: &str) -> Result<EscalationPlan, MessageError> {
    let (channels, roles) = match event_type {
        "ASSAY_SIGNED" => (
            vec![AlertChannel::InApp, AlertChannel::ResendEmail],
            vec!["MINE_OPERATOR", "CUSTOMS_BUYER"],
        ),
        "TAMPER_DETECTED" => (
            vec![
                AlertChannel::InApp,
                AlertChannel::ResendEmail,
                AlertChannel::SendSmsMn,
            ],
            vec!["SECURITY_ADMIN", "LAB_AUDITOR"],
        ),
        "SYNC_CONFLICT" => (
            vec![AlertChannel::InApp, AlertChannel::ResendEmail],
            vec!["SECURITY_ADMIN", "MINE_OPERATOR"],
        ),
        "EXPORT_GATE_BLOCK" => (
            vec![
                AlertChannel::InApp,
                AlertChannel::ResendEmail,
                AlertChannel::SendSmsMn,
            ],
            vec!["SECURITY_ADMIN", "MINE_OPERATOR"],
        ),
        _ => return Err(MessageError::UnsupportedEvent),
    };
    Ok(EscalationPlan {
        event_type: event_type.to_owned(),
        channels,
        recipient_roles: roles.into_iter().map(str::to_owned).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_mongolian_text_to_nfc() {
        assert_eq!(normalize_body("  cafe\u{301}  ").unwrap(), "café");
    }

    #[test]
    fn critical_tamper_uses_both_external_channels() {
        let plan = escalation_plan("TAMPER_DETECTED").unwrap();
        assert!(plan.channels.contains(&AlertChannel::ResendEmail));
        assert!(plan.channels.contains(&AlertChannel::SendSmsMn));
        assert!(
            plan.recipient_roles
                .iter()
                .any(|role| role == "SECURITY_ADMIN")
        );
    }
}
