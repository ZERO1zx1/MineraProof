mod common;

use common::*;
use mineraproof_backend::crypto::ed25519::GENESIS_HASH;
use mineraproof_backend::services::audit_chain::{append, verify_chain, AuditEvent};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn audit_rows_are_append_only_and_the_hash_chain_verifies() {
    let state = test_state().await;
    let chain_id = format!("audit-test-{}", Uuid::now_v7());

    let first = append(
        &state.db,
        &AuditEvent::new("TEST_EVENT_A", Some("ref-a".into()), json!({"n": 1}))
            .chain(chain_id.clone()),
    )
    .await
    .expect("append event A");
    assert_eq!(first.seq, 1);
    assert_eq!(first.prev_hash, GENESIS_HASH);

    let second = append(
        &state.db,
        &AuditEvent::new("TEST_EVENT_B", Some("ref-b".into()), json!({"n": 2}))
            .chain(chain_id.clone()),
    )
    .await
    .expect("append event B");
    assert_eq!(second.seq, 2);
    assert_eq!(second.prev_hash, first.curr_hash);

    let verification = verify_chain(&state.db, &chain_id)
        .await
        .expect("verify chain");
    assert!(verification.valid, "{}", verification.message);
    assert_eq!(verification.checked, 2);
    assert_eq!(verification.head_seq, Some(2));
    assert_eq!(
        verification.head_hash.as_deref(),
        Some(second.curr_hash.as_str())
    );
    assert_eq!(verification.broken_at_seq, None);

    // Database-level immutability: all three mutation verbs must fail.
    let update =
        sqlx::query("UPDATE audit_logs SET event_type = 'HACKED' WHERE chain_id = $1 AND seq = 1")
            .bind(&chain_id)
            .execute(&state.db)
            .await;
    assert!(update.is_err(), "UPDATE must be blocked by trigger");

    let delete = sqlx::query("DELETE FROM audit_logs WHERE chain_id = $1 AND seq = 1")
        .bind(&chain_id)
        .execute(&state.db)
        .await;
    assert!(delete.is_err(), "DELETE must be blocked by trigger");

    let truncate = sqlx::query("TRUNCATE audit_logs").execute(&state.db).await;
    assert!(truncate.is_err(), "TRUNCATE must be blocked by trigger");

    // Rows are untouched after the failed mutations.
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_logs WHERE chain_id = $1")
        .bind(&chain_id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(count, 2);
    let still_valid = verify_chain(&state.db, &chain_id).await.unwrap();
    assert!(still_valid.valid);
}

#[tokio::test]
async fn a_forged_link_is_detected_even_if_rows_were_inserted_out_of_band() {
    let state = test_state().await;
    let chain_id = format!("audit-forged-{}", Uuid::now_v7());

    let first = append(
        &state.db,
        &AuditEvent::new("TEST_EVENT_A", None, json!({"n": 1})).chain(chain_id.clone()),
    )
    .await
    .expect("append genesis link");
    assert_eq!(first.seq, 1);

    // Simulate an attacker with direct INSERT rights (the application role has
    // no UPDATE/DELETE, but INSERT can only add; the chain must expose it).
    sqlx::query(
        r#"
        INSERT INTO audit_logs
            (chain_id, seq, event_type, payload_hash, prev_hash, curr_hash)
        VALUES ($1, 2, 'FORGED_EVENT', $2, $3, $4)
        "#,
    )
    .bind(&chain_id)
    .bind("a".repeat(64))
    .bind("b".repeat(64))
    .bind("c".repeat(64))
    .execute(&state.db)
    .await
    .expect("direct insert is possible; verification must catch it");

    let verification = verify_chain(&state.db, &chain_id).await.unwrap();
    assert!(!verification.valid);
    assert_eq!(verification.broken_at_seq, Some(2));
    assert_eq!(verification.checked, 2);
    assert!(
        verification.message.contains("prev_hash"),
        "unexpected message: {}",
        verification.message
    );
}

#[tokio::test]
async fn concurrent_appends_are_serialised_into_one_contiguous_chain() {
    let state = test_state().await;
    let chain_id = format!("audit-concurrent-{}", Uuid::now_v7());

    let mut handles = Vec::new();
    for worker in 0..8u32 {
        let pool = state.db.clone();
        let chain = chain_id.clone();
        handles.push(tokio::spawn(async move {
            let event = AuditEvent::new(
                "TEST_CONCURRENT_EVENT",
                Some(format!("worker-{worker}")),
                json!({"worker": worker}),
            )
            .chain(chain);
            append(&pool, &event).await.map(|row| row.seq)
        }));
    }

    let mut sequences = Vec::new();
    for handle in handles {
        let seq = handle
            .await
            .expect("append task must not panic")
            .expect("concurrent append must succeed");
        sequences.push(seq);
    }
    sequences.sort_unstable();
    assert_eq!(sequences, (1..=8).collect::<Vec<i64>>());

    let verification = verify_chain(&state.db, &chain_id).await.unwrap();
    assert!(verification.valid, "{}", verification.message);
    assert_eq!(verification.checked, 8);
    assert_eq!(verification.head_seq, Some(8));
}
