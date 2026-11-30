use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLink {
    pub seq: u64,
    pub created_at: String,
    pub actor_id: String,
    pub event_type: String,
    pub payload_jcs_sha256: String,
    pub prev_hash: String,
    pub curr_hash: String,
}

pub fn compute_hash(link: &AuditLink) -> String {
    let material = format!(
        "{}{seq}{}{actor}{event}{payload}",
        link.prev_hash,
        link.created_at,
        seq = link.seq,
        actor = link.actor_id,
        event = link.event_type,
        payload = link.payload_jcs_sha256,
    );
    format!("{:x}", Sha256::digest(material.as_bytes()))
}

pub fn verify_chain(links: &[AuditLink]) -> bool {
    let mut previous = GENESIS_HASH;
    for link in links {
        if link.prev_hash != previous || compute_hash(link) != link.curr_hash {
            return false;
        }
        previous = &link.curr_hash;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_rewritten_entry() {
        let mut link = AuditLink {
            seq: 1,
            created_at: "2026-11-29T00:00:00Z".into(),
            actor_id: "actor-1".into(),
            event_type: "LOT_CREATED".into(),
            payload_jcs_sha256: "a".repeat(64),
            prev_hash: GENESIS_HASH.into(),
            curr_hash: String::new(),
        };
        link.curr_hash = compute_hash(&link);
        assert!(verify_chain(&[link.clone()]));
        link.event_type = "LOT_DELETED".into();
        assert!(!verify_chain(&[link]));
    }
}
