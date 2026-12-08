use crate::crypto::ed25519::{canonical_value, sha256_hex, GENESIS_HASH};
use crate::error::AppError;
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub const DEFAULT_CHAIN_ID: &str = "core";

#[derive(Debug, Clone)]
pub struct AuditEvent {
    pub chain_id: String,
    pub event_type: String,
    pub entity_ref: Option<String>,
    pub actor_passport_id: Option<Uuid>,
    pub actor_role: Option<String>,
    pub payload: Value,
}

impl AuditEvent {
    pub fn new(event_type: impl Into<String>, entity_ref: Option<String>, payload: Value) -> Self {
        Self {
            chain_id: DEFAULT_CHAIN_ID.to_string(),
            event_type: event_type.into(),
            entity_ref,
            actor_passport_id: None,
            actor_role: None,
            payload,
        }
    }

    pub fn actor(mut self, passport_id: Option<Uuid>, role: Option<&str>) -> Self {
        self.actor_passport_id = passport_id;
        self.actor_role = role.map(ToOwned::to_owned);
        self
    }

    pub fn chain(mut self, chain_id: impl Into<String>) -> Self {
        self.chain_id = chain_id.into();
        self
    }

    pub fn payload_hash(&self) -> Result<String, AppError> {
        Ok(sha256_hex(&canonical_value(&self.payload)?))
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AuditRow {
    pub chain_id: String,
    pub seq: i64,
    pub actor_passport_id: Option<Uuid>,
    pub actor_role: Option<String>,
    pub event_type: String,
    pub entity_ref: Option<String>,
    pub payload_hash: String,
    pub prev_hash: String,
    pub curr_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChainVerification {
    pub valid: bool,
    pub chain_id: String,
    pub checked: i64,
    pub head_seq: Option<i64>,
    pub head_hash: Option<String>,
    pub broken_at_seq: Option<i64>,
    pub message: String,
    pub verified_at: DateTime<Utc>,
}

/// Length-prefixed SHA-256 chain link. Length prefixing prevents field
/// concatenation ambiguity (`"ab" + "c"` vs `"a" + "bc"`).
pub fn compute_curr_hash(chain_id: &str, seq: i64, payload_hash: &str, prev_hash: &str) -> String {
    let mut hasher = Sha256::new();
    feed(&mut hasher, chain_id.as_bytes());
    feed(&mut hasher, seq.to_string().as_bytes());
    feed(&mut hasher, payload_hash.as_bytes());
    feed(&mut hasher, prev_hash.as_bytes());
    hex::encode(hasher.finalize())
}

fn feed(hasher: &mut Sha256, field: &[u8]) {
    hasher.update((field.len() as u64).to_be_bytes());
    hasher.update(field);
}

/// Append one event inside an existing transaction. The advisory lock is held
/// until the caller commits, serialising the chain across all processes.
pub async fn append_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    event: &AuditEvent,
) -> Result<AuditRow, AppError> {
    sqlx::query("SELECT audit_chain_lock($1)")
        .bind(&event.chain_id)
        .execute(&mut **tx)
        .await?;

    let head: Option<(i64, String)> = sqlx::query_as(
        "SELECT seq, curr_hash::text FROM audit_logs WHERE chain_id = $1 ORDER BY seq DESC LIMIT 1",
    )
    .bind(&event.chain_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (seq, prev_hash) = match head {
        Some((seq, curr_hash)) => (seq + 1, curr_hash),
        None => (1, GENESIS_HASH.to_string()),
    };

    let payload_hash = event.payload_hash()?;
    let curr_hash = compute_curr_hash(&event.chain_id, seq, &payload_hash, &prev_hash);
    let created_at = Utc::now();

    sqlx::query(
        r#"
        INSERT INTO audit_logs (
            chain_id, seq, actor_passport_id, actor_role, event_type, entity_ref,
            payload_hash, prev_hash, curr_hash, created_at
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
        "#,
    )
    .bind(&event.chain_id)
    .bind(seq)
    .bind(event.actor_passport_id)
    .bind(&event.actor_role)
    .bind(&event.event_type)
    .bind(&event.entity_ref)
    .bind(&payload_hash)
    .bind(&prev_hash)
    .bind(&curr_hash)
    .bind(created_at)
    .execute(&mut **tx)
    .await?;

    Ok(AuditRow {
        chain_id: event.chain_id.clone(),
        seq,
        actor_passport_id: event.actor_passport_id,
        actor_role: event.actor_role.clone(),
        event_type: event.event_type.clone(),
        entity_ref: event.entity_ref.clone(),
        payload_hash,
        prev_hash,
        curr_hash,
        created_at,
    })
}

pub async fn append(pool: &PgPool, event: &AuditEvent) -> Result<AuditRow, AppError> {
    let mut tx = pool.begin().await?;
    let row = append_in_tx(&mut tx, event).await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn head(pool: &PgPool, chain_id: &str) -> Result<Option<(i64, String)>, AppError> {
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT seq, curr_hash::text FROM audit_logs WHERE chain_id = $1 ORDER BY seq DESC LIMIT 1",
    )
    .bind(chain_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

/// Read a page of the append-only audit log, newest first. This is a read-only
/// projection for the SECURITY_ADMIN portal; `/audit/verify` still recomputes
/// every link.
pub async fn list(
    pool: &PgPool,
    chain_id: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<AuditRow>, AppError> {
    let limit = limit.clamp(1, 500);
    let offset = offset.max(0);
    let rows = sqlx::query_as::<_, AuditRow>(
        r#"
        SELECT chain_id,
               seq,
               actor_passport_id,
               actor_role,
               event_type,
               entity_ref,
               payload_hash::text AS payload_hash,
               prev_hash::text AS prev_hash,
               curr_hash::text AS curr_hash,
               created_at
        FROM audit_logs
        WHERE chain_id = $1
        ORDER BY seq DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(chain_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Walk the whole chain and recompute every link. This never mutates data.
pub async fn verify_chain(pool: &PgPool, chain_id: &str) -> Result<ChainVerification, AppError> {
    #[derive(sqlx::FromRow)]
    struct Row {
        seq: i64,
        payload_hash: String,
        prev_hash: String,
        curr_hash: String,
    }

    let rows = sqlx::query_as::<_, Row>(
        r#"
        SELECT seq, payload_hash::text, prev_hash::text, curr_hash::text
        FROM audit_logs
        WHERE chain_id = $1
        ORDER BY seq ASC
        "#,
    )
    .bind(chain_id)
    .fetch_all(pool)
    .await?;

    let mut expected_prev = GENESIS_HASH.to_string();
    let mut expected_seq = 1i64;
    let mut head_hash = None;

    for row in &rows {
        let broken = |message: String, seq: i64| ChainVerification {
            valid: false,
            chain_id: chain_id.to_string(),
            checked: rows.len() as i64,
            head_seq: Some(row.seq),
            head_hash: Some(row.curr_hash.clone()),
            broken_at_seq: Some(seq),
            message,
            verified_at: Utc::now(),
        };

        if row.seq != expected_seq {
            return Ok(broken(
                format!("expected seq {expected_seq}, found {}", row.seq),
                row.seq,
            ));
        }
        if !eq_hash(&row.prev_hash, &expected_prev) {
            return Ok(broken(
                "prev_hash does not match the previous link".to_string(),
                row.seq,
            ));
        }
        let computed = compute_curr_hash(chain_id, row.seq, &row.payload_hash, &row.prev_hash);
        if !eq_hash(&row.curr_hash, &computed) {
            return Ok(broken(
                "curr_hash does not match the recomputed SHA-256 link".to_string(),
                row.seq,
            ));
        }
        expected_prev = computed;
        expected_seq += 1;
        head_hash = Some(row.curr_hash.clone());
    }

    Ok(ChainVerification {
        valid: true,
        chain_id: chain_id.to_string(),
        checked: rows.len() as i64,
        head_seq: rows.last().map(|row| row.seq),
        head_hash,
        broken_at_seq: None,
        message: if rows.is_empty() {
            "chain is empty".to_string()
        } else {
            "audit chain verified".to_string()
        },
        verified_at: Utc::now(),
    })
}

fn eq_hash(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_changes_with_every_field() {
        let base = compute_curr_hash("core", 1, "aa", GENESIS_HASH);
        assert_ne!(base, compute_curr_hash("core", 2, "aa", GENESIS_HASH));
        assert_ne!(base, compute_curr_hash("other", 1, "aa", GENESIS_HASH));
        assert_ne!(base, compute_curr_hash("core", 1, "bb", GENESIS_HASH));
        assert_ne!(base, compute_curr_hash("core", 1, "aa", "ff"));
    }
}
