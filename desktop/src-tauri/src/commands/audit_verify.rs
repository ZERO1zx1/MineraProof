use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub chain_id: String,
    pub seq: i64,
    pub payload_hash: String,
    pub prev_hash: Option<String>,
    pub curr_hash: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditVerifyResult {
    pub valid: bool,
    pub checked: usize,
    pub broken_at_seq: Option<i64>,
    pub message: String,
}

/// Verify SHA-256 audit hash chain locally.
/// Each curr_hash should equal SHA256(chain_id|seq|payload_hash|prev_hash).
#[tauri::command]
pub async fn verify_audit_chain(entries: Vec<AuditEntry>) -> Result<AuditVerifyResult, String> {
    Ok(verify_chain(&entries))
}

pub fn verify_chain(entries: &[AuditEntry]) -> AuditVerifyResult {
    if entries.is_empty() {
        return AuditVerifyResult {
            valid: true,
            checked: 0,
            broken_at_seq: None,
            message: "Empty chain".to_string(),
        };
    }

    let mut prev: Option<String> = None;
    for (i, e) in entries.iter().enumerate() {
        let expected_prev = prev.as_deref().unwrap_or("GENESIS");
        let actual_prev = e.prev_hash.as_deref().unwrap_or("GENESIS");
        if normalize(actual_prev) != normalize(expected_prev) {
            return AuditVerifyResult {
                valid: false,
                checked: i + 1,
                broken_at_seq: Some(e.seq),
                message: format!("prev_hash mismatch at seq {}", e.seq),
            };
        }

        let material = format!(
            "{}|{}|{}|{}",
            e.chain_id,
            e.seq,
            normalize(&e.payload_hash),
            normalize(actual_prev)
        );
        let mut hasher = Sha256::new();
        hasher.update(material.as_bytes());
        let computed = hex::encode(hasher.finalize());
        if normalize(&e.curr_hash) != computed {
            return AuditVerifyResult {
                valid: false,
                checked: i + 1,
                broken_at_seq: Some(e.seq),
                message: format!("curr_hash mismatch at seq {}", e.seq),
            };
        }
        prev = Some(computed);
    }

    AuditVerifyResult {
        valid: true,
        checked: entries.len(),
        broken_at_seq: None,
        message: "Audit chain verified".to_string(),
    }
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(chain: &str, seq: i64, payload: &str, prev: &str) -> AuditEntry {
        let payload_n = payload.trim().to_lowercase();
        let prev_n = prev.trim().to_lowercase();
        let material = format!("{}|{}|{}|{}", chain, seq, payload_n, prev_n);
        let mut hasher = Sha256::new();
        hasher.update(material.as_bytes());
        let curr = hex::encode(hasher.finalize());
        AuditEntry {
            chain_id: chain.to_string(),
            seq,
            payload_hash: payload_n,
            prev_hash: Some(prev_n),
            curr_hash: curr,
        }
    }

    #[test]
    fn verifies_valid_chain() {
        let e1 = mk("lots", 1, "aaa", "GENESIS");
        let e2 = mk("lots", 2, "bbb", &e1.curr_hash);
        let res = verify_chain(&[e1, e2]);
        assert!(res.valid);
        assert_eq!(res.checked, 2);
    }

    #[test]
    fn detects_tampered_entry() {
        let e1 = mk("lots", 1, "aaa", "GENESIS");
        let mut e2 = mk("lots", 2, "bbb", &e1.curr_hash);
        e2.payload_hash = "tampered".to_string();
        let res = verify_chain(&[e1, e2]);
        assert!(!res.valid);
        assert_eq!(res.broken_at_seq, Some(2));
    }
}
