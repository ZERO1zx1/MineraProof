use crate::config::Config;
use crate::extensions::anchor_hook::{AnchorHook, NoopAnchor};
use chrono::{DateTime, Utc};
use ed25519_dalek::SigningKey;
use jsonwebtoken::{DecodingKey, EncodingKey, Validation};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: PgPool,
    pub jwt_signing: Arc<SigningKey>,
    pub jwt_encoding: Arc<EncodingKey>,
    pub jwt_decoding: Arc<DecodingKey>,
    pub jwt_validation: Arc<Validation>,
    pub passport_signing: Arc<SigningKey>,
    pub ws_hub: WsHub,
    pub anchor: Arc<dyn AnchorHook>,
    pub started_at: DateTime<Utc>,
}

impl AppState {
    pub fn noop_anchor() -> Arc<dyn AnchorHook> {
        Arc::new(NoopAnchor)
    }
}

/// In-process pub/sub used to push one-time login tickets to the desktop that
/// opened a challenge WebSocket, and challenge details to the approving phone.
/// Channels are keyed by challenge `jti`.
#[derive(Clone, Default)]
pub struct WsHub {
    inner: Arc<RwLock<HashMap<String, broadcast::Sender<String>>>>,
}

impl WsHub {
    pub async fn subscribe(&self, key: &str) -> broadcast::Receiver<String> {
        let mut map = self.inner.write().await;
        let tx = map
            .entry(key.to_string())
            .or_insert_with(|| broadcast::channel(32).0)
            .clone();
        tx.subscribe()
    }

    /// Returns the number of subscribers that received the message.
    pub async fn publish(&self, key: &str, msg: String) -> usize {
        let map = self.inner.read().await;
        match map.get(key) {
            Some(tx) => tx.send(msg).unwrap_or(0),
            None => 0,
        }
    }

    /// Remove a channel. Existing receivers keep their clones and observe the
    /// channel closing on the next `recv()`.
    pub async fn remove(&self, key: &str) {
        let mut map = self.inner.write().await;
        map.remove(key);
    }

    pub async fn active_channels(&self) -> usize {
        self.inner.read().await.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hub_roundtrip() {
        let hub = WsHub::default();
        let mut rx = hub.subscribe("abc").await;
        assert_eq!(hub.publish("abc", "hello".into()).await, 1);
        assert_eq!(rx.recv().await.unwrap(), "hello");
        hub.remove("abc").await;
    }
}
