mod common;

use common::*;
use mineraproof_backend::crypto::ed25519::GENESIS_HASH;
use mineraproof_backend::middleware::rbac::Role;
use mineraproof_backend::services::lot_service::apply_revision;
use mineraproof_backend::services::sync_engine::{process_push, SyncPushRequest, SyncRecord};
use uuid::Uuid;

#[tokio::test]
async fn stale_parent_hash_returns_409_sync_conflict_and_records_it() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::LabAuditor, true, None, 0).await;
    let actor = actor_for(&passport);
    let signing = passport.signing.as_ref().unwrap();
    let lot_code = unique_lot_code("SYNC-CONFLICT");
    let pdf_sha = pdf_sha(CLEAN_PDF);

    // Seed revision 0 so the server head moves away from genesis.
    let rev0 = revision_payload(
        &lot_code,
        0,
        None,
        &pdf_sha,
        CLEAN_PDF.len() as i64,
        "ACTIVE",
    );
    let sig0 = sign_payload(signing, &rev0);
    let accepted0 = apply_revision(&state, &actor, rev0, &sig0, Uuid::now_v7(), None)
        .await
        .expect("revision 0 accepted");
    assert_eq!(accepted0.effective_revision, 0);
    assert_eq!(accepted0.rev_hash.len(), 64);

    // A mobile client that has been offline still believes the head is genesis.
    let stale = revision_payload(
        &lot_code,
        1,
        Some(GENESIS_HASH),
        &pdf_sha,
        CLEAN_PDF.len() as i64,
        "HOLD",
    );
    let stale_sig = sign_payload(signing, &stale);
    let record = SyncRecord {
        idempotency_key: Uuid::now_v7(),
        payload: stale,
        device_sig: stale_sig,
        pdf_base64: None,
    };

    let err = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![record],
        },
    )
    .await
    .unwrap_err();

    assert_api_error(&err, http::StatusCode::CONFLICT, "SYNC_CONFLICT");
    match &err {
        mineraproof_backend::error::AppError::Api(_, _, _, Some(details)) => {
            assert_eq!(
                details.get("server_head_hash").and_then(|v| v.as_str()),
                Some(accepted0.rev_hash.as_str()),
                "409 details must expose the server head for conflict resolution"
            );
            assert_eq!(
                details.get("expected_parent_hash").and_then(|v| v.as_str()),
                Some(GENESIS_HASH)
            );
        }
        other => panic!("SYNC_CONFLICT must carry structured details: {other:?}"),
    }

    // The rejected payload is stored for the conflict inbox.
    let conflicts: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT lot_code, expected_parent_hash::text, server_head_hash::text \
         FROM sync_conflicts WHERE lot_code = $1",
    )
    .bind(&lot_code)
    .fetch_all(&state.db)
    .await
    .unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].1.as_deref(), Some(GENESIS_HASH));
    assert_eq!(conflicts[0].2.as_deref(), Some(accepted0.rev_hash.as_str()));

    // Conflicts are audit-visible and the core chain must remain intact.
    let audited: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM audit_logs
        WHERE chain_id = 'core'
          AND event_type = 'SYNC_CONFLICT_RECORDED'
          AND entity_ref = $1
        "#,
    )
    .bind(&lot_code)
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(audited, 1);

    let verification = mineraproof_backend::services::audit_chain::verify_chain(&state.db, "core")
        .await
        .unwrap();
    assert!(verification.valid, "{}", verification.message);
}

#[tokio::test]
async fn idempotent_replay_does_not_create_a_second_revision() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::LabAuditor, true, None, 0).await;
    let actor = actor_for(&passport);
    let signing = passport.signing.as_ref().unwrap();
    let lot_code = unique_lot_code("SYNC-IDEMPOTENT");
    let pdf_sha = pdf_sha(CLEAN_PDF);
    let idempotency_key = Uuid::now_v7();

    let rev0 = revision_payload(
        &lot_code,
        0,
        None,
        &pdf_sha,
        CLEAN_PDF.len() as i64,
        "ACTIVE",
    );
    let record = SyncRecord {
        idempotency_key,
        payload: rev0.clone(),
        device_sig: sign_payload(signing, &rev0),
        pdf_base64: None,
    };

    let first = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![record.clone()],
        },
    )
    .await
    .expect("first push accepted");
    assert_eq!(first.processed, 1);
    assert_eq!(first.idempotent, 0);
    let rev_hash = first.accepted[0].rev_hash.clone();
    assert_eq!(first.accepted[0].effective_revision, 0);

    // Network retry of the exact same outbox item.
    let retry = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![record],
        },
    )
    .await
    .expect("retry is idempotent");
    assert_eq!(retry.processed, 1);
    assert_eq!(retry.idempotent, 1);
    assert!(retry.accepted[0].idempotent);
    assert_eq!(retry.accepted[0].rev_hash, rev_hash);

    let revision_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM lot_revisions WHERE idempotency_key = $1")
            .bind(idempotency_key)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(
        revision_count, 1,
        "idempotent retry must not duplicate rows"
    );

    // Reusing the key for a different payload is a hard conflict, not a retry.
    let mut altered = rev0;
    altered["truckPlate"] = serde_json::json!("DIFFERENT-9999");
    let altered_record = SyncRecord {
        idempotency_key,
        payload: altered.clone(),
        device_sig: sign_payload(signing, &altered),
        pdf_base64: None,
    };
    let reuse = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![altered_record],
        },
    )
    .await
    .unwrap_err();
    assert_api_error(&reuse, http::StatusCode::CONFLICT, "IDEMPOTENCY_KEY_REUSED");

    // A proper follow-up revision uses the server head as its parent.
    let rev1 = revision_payload(
        &lot_code,
        1,
        Some(&rev_hash),
        &pdf_sha,
        CLEAN_PDF.len() as i64,
        "HOLD",
    );
    let push1 = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![SyncRecord {
                idempotency_key: Uuid::now_v7(),
                payload: rev1.clone(),
                device_sig: sign_payload(signing, &rev1),
                pdf_base64: None,
            }],
        },
    )
    .await
    .expect("revision 1 accepted");
    assert_eq!(push1.accepted[0].effective_revision, 1);
    assert_eq!(push1.accepted[0].status, "HOLD");
}

#[tokio::test]
async fn revision_numbers_must_be_contiguous() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::LabAuditor, true, None, 0).await;
    let actor = actor_for(&passport);
    let signing = passport.signing.as_ref().unwrap();
    let lot_code = unique_lot_code("SYNC-GAP");
    let pdf_sha = pdf_sha(CLEAN_PDF);

    let rev0 = revision_payload(
        &lot_code,
        0,
        None,
        &pdf_sha,
        CLEAN_PDF.len() as i64,
        "ACTIVE",
    );
    let sig0 = sign_payload(signing, &rev0);
    let out0 = apply_revision(&state, &actor, rev0, &sig0, Uuid::now_v7(), None)
        .await
        .expect("revision 0 accepted");

    // Correct parent, but skips revision 1.
    let rev2 = revision_payload(
        &lot_code,
        2,
        Some(&out0.rev_hash),
        &pdf_sha,
        CLEAN_PDF.len() as i64,
        "HOLD",
    );
    let sig2 = sign_payload(signing, &rev2);
    let err = apply_revision(&state, &actor, rev2, &sig2, Uuid::now_v7(), None)
        .await
        .unwrap_err();
    assert_api_error(&err, http::StatusCode::CONFLICT, "REVISION_OUT_OF_ORDER");
}
