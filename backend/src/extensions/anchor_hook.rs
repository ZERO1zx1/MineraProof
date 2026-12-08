#[derive(Debug, Clone, serde::Serialize)]
pub struct AnchorReceipt {
    pub provider: String,
    pub reference: String,
}

/// Optional future extension point for Groth16 ZK-SNARK / EVM anchoring. The
/// core backend never depends on it: the no-op implementation is the default.
pub trait AnchorHook: Send + Sync {
    fn anchor_hash(&self, _hash: &str) -> Option<AnchorReceipt> {
        None
    }
}

#[derive(Default)]
pub struct NoopAnchor;

impl AnchorHook for NoopAnchor {}
