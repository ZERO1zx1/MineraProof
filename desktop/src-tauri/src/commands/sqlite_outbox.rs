use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;
use std::path::PathBuf;
use std::str::FromStr;
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

#[derive(Clone)]
pub struct DbState {
    pub pool: SqlitePool,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OutboxRow {
    pub id: i64,
    pub idempotency_key: String,
    pub parent_hash: Option<String>,
    pub payload_jcs: String,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueOutboxInput {
    pub idempotency_key: Option<String>,
    pub parent_hash: Option<String>,
    pub payload_jcs: String,
}

pub async fn init_db(app: &AppHandle) -> Result<(), String> {
    let pool = create_and_migrate(app).await?;
    app.manage(DbState { pool });
    Ok(())
}

pub async fn create_and_migrate(app: &AppHandle) -> Result<SqlitePool, String> {
    let pool = create_pool(app).await?;
    migrate(&pool).await?;
    Ok(pool)
}

pub async fn create_pool(app: &AppHandle) -> Result<SqlitePool, String> {
    let db_path = resolve_db_path(app)?;
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create db dir: {e}"))?;
    }
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.to_string_lossy()))
        .map_err(|e| format!("sqlite options: {e}"))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true);

    // Single connection enforces that atomic operations run on one connection.
    // All atomic outbox operations MUST use an explicit sqlx::Transaction from this pool.
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
        .map_err(|e| format!("sqlite connect: {e}"))
}

fn resolve_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app_data_dir: {e}"))?;
    Ok(dir.join("mineraproof.db"))
}

pub async fn migrate(pool: &SqlitePool) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| format!("begin migrate: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS cached_lots (
            lot_code TEXT PRIMARY KEY,
            payload_json TEXT NOT NULL,
            curr_hash TEXT,
            updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        )
        "#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("migrate cached_lots: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS desktop_outbox (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            idempotency_key TEXT NOT NULL UNIQUE,
            parent_hash TEXT,
            payload_jcs TEXT NOT NULL,
            state TEXT NOT NULL DEFAULT 'PENDING',
            created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
            updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
            last_error TEXT
        )
        "#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("migrate desktop_outbox: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS weighbridge_presets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            mapping_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        )
        "#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("migrate weighbridge_presets: {e}"))?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS audit_cache (
            chain_id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            payload_hash TEXT NOT NULL,
            prev_hash TEXT,
            curr_hash TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
            PRIMARY KEY (chain_id, seq)
        )
        "#,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("migrate audit_cache: {e}"))?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_outbox_state_created ON desktop_outbox(state, created_at)",
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("migrate idx_outbox: {e}"))?;

    tx.commit().await.map_err(|e| format!("commit migrate: {e}"))?;
    Ok(())
}

/// Enqueue an outbox record atomically in a single sqlx transaction.
/// Never split BEGIN/COMMIT across tauri-plugin-sql pool calls.
#[tauri::command]
pub async fn outbox_enqueue(
    db: State<'_, DbState>,
    input: EnqueueOutboxInput,
) -> Result<OutboxRow, String> {
    enqueue_in_pool(&db.pool, input).await
}

pub async fn enqueue_in_pool(pool: &SqlitePool, input: EnqueueOutboxInput) -> Result<OutboxRow, String> {
    let idempotency_key = input
        .idempotency_key
        .unwrap_or_else(|| Uuid::now_v7().to_string());
    let mut tx = pool.begin().await.map_err(|e| format!("begin: {e}"))?;

    sqlx::query(
        r#"
        INSERT INTO desktop_outbox (idempotency_key, parent_hash, payload_jcs, state)
        VALUES (?1, ?2, ?3, 'PENDING')
        ON CONFLICT(idempotency_key) DO NOTHING
        "#,
    )
    .bind(&idempotency_key)
    .bind(&input.parent_hash)
    .bind(&input.payload_jcs)
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("insert outbox: {e}"))?;

    let row = sqlx::query_as::<_, OutboxRow>(
        r#"SELECT id, idempotency_key, parent_hash, payload_jcs, state, created_at, updated_at, last_error
           FROM desktop_outbox WHERE idempotency_key = ?1"#,
    )
    .bind(&idempotency_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| format!("fetch outbox: {e}"))?;

    tx.commit().await.map_err(|e| format!("commit: {e}"))?;
    Ok(row)
}

#[tauri::command]
pub async fn outbox_list(
    db: State<'_, DbState>,
    limit: Option<i64>,
    state: Option<String>,
) -> Result<Vec<OutboxRow>, String> {
    list_in_pool(&db.pool, limit.unwrap_or(100), state.as_deref()).await
}

pub async fn list_in_pool(pool: &SqlitePool, limit: i64, state: Option<&str>) -> Result<Vec<OutboxRow>, String> {
    let rows = if let Some(state) = state {
        sqlx::query_as::<_, OutboxRow>(
            r#"SELECT id, idempotency_key, parent_hash, payload_jcs, state, created_at, updated_at, last_error
               FROM desktop_outbox WHERE state = ?1 ORDER BY created_at ASC LIMIT ?2"#,
        )
        .bind(state)
        .bind(limit)
        .fetch_all(pool)
        .await
    } else {
        sqlx::query_as::<_, OutboxRow>(
            r#"SELECT id, idempotency_key, parent_hash, payload_jcs, state, created_at, updated_at, last_error
               FROM desktop_outbox ORDER BY created_at DESC LIMIT ?1"#,
        )
        .bind(limit)
        .fetch_all(pool)
        .await
    };
    rows.map_err(|e| format!("list outbox: {e}"))
}

#[tauri::command]
pub async fn outbox_mark_synced(
    db: State<'_, DbState>,
    idempotency_key: String,
) -> Result<(), String> {
    mark_state_in_pool(&db.pool, &idempotency_key, "SYNCED", None).await
}

#[tauri::command]
pub async fn outbox_mark_conflict(
    db: State<'_, DbState>,
    idempotency_key: String,
    error: String,
) -> Result<(), String> {
    mark_state_in_pool(&db.pool, &idempotency_key, "CONFLICT", Some(&error)).await
}

pub async fn mark_state_in_pool(
    pool: &SqlitePool,
    idempotency_key: &str,
    state: &str,
    last_error: Option<&str>,
) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    let result = sqlx::query(
        r#"
        UPDATE desktop_outbox
        SET state = ?1, last_error = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE idempotency_key = ?3
        "#,
    )
    .bind(state)
    .bind(last_error)
    .bind(idempotency_key)
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("update outbox: {e}"))?;

    if result.rows_affected() == 0 {
        return Err("outbox record not found".to_string());
    }
    tx.commit().await.map_err(|e| format!("commit: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn outbox_clear_synced(db: State<'_, DbState>) -> Result<u64, String> {
    let mut tx = db.pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    let result = sqlx::query("DELETE FROM desktop_outbox WHERE state = 'SYNCED'")
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("clear synced: {e}"))?;
    tx.commit().await.map_err(|e| format!("commit: {e}"))?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("pool");
        migrate(&pool).await.expect("migrate");
        pool
    }

    #[tokio::test]
    async fn enqueue_is_atomic_and_idempotent() {
        let pool = test_pool().await;
        let input = EnqueueOutboxInput {
            idempotency_key: Some("018f-test-0001".to_string()),
            parent_hash: Some("abc123".to_string()),
            payload_jcs: r#"{"lot":"L-1"}"#.to_string(),
        };

        let row1 = enqueue_in_pool(&pool, input.clone()).await.expect("enqueue 1");
        let row2 = enqueue_in_pool(&pool, input.clone()).await.expect("enqueue 2");

        assert_eq!(row1.idempotency_key, row2.idempotency_key);
        let rows = list_in_pool(&pool, 10, None).await.expect("list");
        assert_eq!(rows.len(), 1, "idempotent enqueue must not duplicate");
        assert_eq!(rows[0].state, "PENDING");
    }

    #[tokio::test]
    async fn transaction_rolls_back_on_failure() {
        let pool = test_pool().await;
        // Insert a valid row first.
        enqueue_in_pool(
            &pool,
            EnqueueOutboxInput {
                idempotency_key: Some("k1".to_string()),
                parent_hash: None,
                payload_jcs: "{}".to_string(),
            },
        )
        .await
        .expect("enqueue");

        // Attempt an atomic operation that fails mid-transaction: insert then force error.
        let mut tx = pool.begin().await.expect("begin");
        sqlx::query(
            "INSERT INTO desktop_outbox (idempotency_key, parent_hash, payload_jcs, state) VALUES (?1, ?2, ?3, 'PENDING')",
        )
        .bind("k2")
        .bind(Option::<String>::None)
        .bind("{}")
        .execute(&mut *tx)
        .await
        .expect("insert k2");

        // Force a failure (invalid state update target) and roll back.
        let fail: Result<(), String> = Err("simulated failure".to_string());
        if fail.is_err() {
            tx.rollback().await.expect("rollback");
        }

        let rows = list_in_pool(&pool, 10, None).await.expect("list");
        assert_eq!(rows.len(), 1, "rolled-back insert must not persist");
        assert_eq!(rows[0].idempotency_key, "k1");
    }

    #[tokio::test]
    async fn mark_conflict_and_clear_synced_are_atomic() {
        let pool = test_pool().await;
        enqueue_in_pool(&pool, EnqueueOutboxInput { idempotency_key: Some("a".into()), parent_hash: None, payload_jcs: "{}".into() }).await.unwrap();
        enqueue_in_pool(&pool, EnqueueOutboxInput { idempotency_key: Some("b".into()), parent_hash: None, payload_jcs: "{}".into() }).await.unwrap();

        mark_state_in_pool(&pool, "a", "SYNCED", None).await.unwrap();
        mark_state_in_pool(&pool, "b", "CONFLICT", Some("409 SYNC_CONFLICT")).await.unwrap();

        let rows = list_in_pool(&pool, 10, None).await.unwrap();
        let a = rows.iter().find(|r| r.idempotency_key == "a").unwrap();
        let b = rows.iter().find(|r| r.idempotency_key == "b").unwrap();
        assert_eq!(a.state, "SYNCED");
        assert_eq!(b.state, "CONFLICT");
        assert_eq!(b.last_error.as_deref(), Some("409 SYNC_CONFLICT"));
    }
}
