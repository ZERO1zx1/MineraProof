use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Conflict {
    pub conflict_id: Uuid,
    pub server_head_hash: String,
    pub server_revision: u64,
}

pub fn optimistic_check(
    expected_parent_hash: &str,
    server_head_hash: &str,
    server_revision: u64,
) -> Result<(), Conflict> {
    if expected_parent_hash == server_head_hash {
        Ok(())
    } else {
        Err(Conflict {
            conflict_id: Uuid::new_v4(),
            server_head_hash: server_head_hash.to_owned(),
            server_revision,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_silently_accepts_an_offline_fork() {
        let error = optimistic_check(&"0".repeat(64), &"1".repeat(64), 1).unwrap_err();
        assert_eq!(error.server_revision, 1);
    }
}
