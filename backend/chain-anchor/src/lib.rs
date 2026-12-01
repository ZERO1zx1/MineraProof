pub mod revocation;

use mineraproof_trust_core::{RevisionHead, RevisionState, TrustError};

pub fn receipt_confirmed(head: RevisionHead) -> Result<RevisionHead, TrustError> {
    head.transition(RevisionState::AnchoredEffective)
}

pub fn receipt_reorged(head: RevisionHead) -> Result<RevisionHead, TrustError> {
    head.transition(RevisionState::QueuedForAnchor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorg_does_not_advance_effective_revision() {
        let head = RevisionHead {
            latest_revision: 3,
            effective_revision: 2,
            state: RevisionState::AnchorSubmitted,
        };
        let reverted = receipt_reorged(head).unwrap();
        assert_eq!(reverted.effective_revision, 2);
        assert_eq!(reverted.state, RevisionState::QueuedForAnchor);
    }
}
