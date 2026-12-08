mod common;

use axum::body::{to_bytes, Body};
use axum::http::Request;
use base64::{engine::general_purpose::STANDARD, Engine};
use common::*;
use mineraproof_backend::crypto::ed25519::GENESIS_HASH;
use mineraproof_backend::crypto::pdf_guard::{guard_pdf, inspect_pdf};
use mineraproof_backend::middleware::rbac::Role;
use mineraproof_backend::services::lot_service::{
    apply_portal_revision, apply_revision, export_decision, list_revisions, verify_pdf_hash,
    void_lot, ExportDecision,
};
use mineraproof_backend::services::sync_engine::{process_push, SyncPushRequest, SyncRecord};
use tower::ServiceExt;
use uuid::Uuid;

#[test]
fn pdf_guard_detects_one_byte_tampering_and_shadow_bytes() {
    let clean = inspect_pdf(CLEAN_PDF);
    assert!(clean.has_pdf_header);
    assert!(clean.has_clean_eof);
    assert!(!clean.additional_pdf_header);
    assert!(guard_pdf(CLEAN_PDF).is_ok());

    // One flipped byte must change the SHA-256 while the envelope remains a PDF.
    let mut tampered = CLEAN_PDF.to_vec();
    tampered[10] ^= 0x01;
    let tampered_report = inspect_pdf(&tampered);
    assert_ne!(clean.sha256, tampered_report.sha256);
    assert!(tampered_report.has_clean_eof);

    // Even a single byte after the final %%EOF is a shadow-attack signal.
    let mut one_extra_byte = CLEAN_PDF.to_vec();
    one_extra_byte.push(0x00);
    assert!(!inspect_pdf(&one_extra_byte).has_clean_eof);
    assert_eq!(
        guard_pdf(&one_extra_byte).unwrap_err().code(),
        "PDF_SHADOW_ATTACK"
    );

    // A hidden second PDF composited after the first is also rejected.
    let mut second_header = CLEAN_PDF.to_vec();
    second_header.extend_from_slice(b"%PDF-1.7\n%%EOF\n");
    assert_eq!(
        guard_pdf(&second_header).unwrap_err().code(),
        "PDF_SHADOW_ATTACK"
    );

    // Missing header.
    assert_eq!(
        guard_pdf(b"not a pdf at all").unwrap_err().code(),
        "PDF_HEADER_MISSING"
    );

    // Signed PDFs may contain a signature gap, but malformed ranges are fatal.
    let signed = b"%PDF-1.7\n/ByteRange [0 20 24 10]\nTAIL\n%%EOF\n";
    assert!(guard_pdf(signed).is_ok());
    let overlapping = b"%PDF-1.7\n/ByteRange [0 40 20 10]\n%%EOF\n";
    assert_eq!(
        guard_pdf(overlapping).unwrap_err().code(),
        "PDF_BYTERANGE_INVALID"
    );
    let out_of_bounds = b"%PDF-1.7\n/ByteRange [0 10 900 10]\n%%EOF\n";
    assert_eq!(
        guard_pdf(out_of_bounds).unwrap_err().code(),
        "PDF_BYTERANGE_INVALID"
    );
}

#[tokio::test]
async fn tampered_pdfs_are_rejected_and_voided_lots_are_irreversible() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::LabAuditor, true, None, 0).await;
    let actor = actor_for(&passport);
    let signing = passport.signing.as_ref().unwrap();
    let lot_code = unique_lot_code("VOID-GUARD");
    // A unique comment gives this run its own SHA-256 even though the test
    // database survives repeated executions.
    let unique_pdf = format!(
        "%PDF-1.7\n% {lot_code}\n1 0 obj << /Type /Catalog >> endobj\ntrailer <<>>\n%%EOF\n"
    )
    .into_bytes();
    let sha = pdf_sha(&unique_pdf);

    let rev0 = revision_payload(&lot_code, 0, None, &sha, unique_pdf.len() as i64, "ACTIVE");
    let first = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![SyncRecord {
                idempotency_key: Uuid::now_v7(),
                payload: rev0.clone(),
                device_sig: sign_payload(signing, &rev0),
                pdf_base64: Some(STANDARD.encode(&unique_pdf)),
            }],
        },
    )
    .await
    .expect("clean PDF revision accepted");
    let rev_hash = first.accepted[0].rev_hash.clone();
    assert_eq!(first.accepted[0].pdf_sha256, sha);
    assert!(first.accepted[0].eof_clean);

    // The registry can authenticate the exact bytes offline.
    let verified = verify_pdf_hash(&state, &sha, None).await.unwrap();
    assert_eq!(verified.status, "VERIFIED");
    assert_eq!(verified.lot_code.as_deref(), Some(lot_code.as_str()));

    // A client can sign any hash it likes; the server still rejects shadow bytes.
    let mut shadow_pdf = unique_pdf.clone();
    shadow_pdf.extend_from_slice(b"HIDDEN");
    let shadow_sha = pdf_sha(&shadow_pdf);
    let shadow_rev = revision_payload(
        &lot_code,
        1,
        Some(&rev_hash),
        &shadow_sha,
        shadow_pdf.len() as i64,
        "HOLD",
    );
    let shadow_err = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![SyncRecord {
                idempotency_key: Uuid::now_v7(),
                payload: shadow_rev.clone(),
                device_sig: sign_payload(signing, &shadow_rev),
                pdf_base64: Some(STANDARD.encode(&shadow_pdf)),
            }],
        },
    )
    .await
    .unwrap_err();
    assert_api_error(
        &shadow_err,
        http::StatusCode::UNPROCESSABLE_ENTITY,
        "PDF_SHADOW_ATTACK",
    );

    // Clean bytes with a mismatching signed hash are rejected too.
    let mismatch_rev = revision_payload(
        &lot_code,
        1,
        Some(&rev_hash),
        &"0".repeat(64),
        unique_pdf.len() as i64,
        "HOLD",
    );
    let mismatch_err = process_push(
        &state,
        &actor,
        SyncPushRequest {
            records: vec![SyncRecord {
                idempotency_key: Uuid::now_v7(),
                payload: mismatch_rev.clone(),
                device_sig: sign_payload(signing, &mismatch_rev),
                pdf_base64: Some(STANDARD.encode(&unique_pdf)),
            }],
        },
    )
    .await
    .unwrap_err();
    assert_api_error(
        &mismatch_err,
        http::StatusCode::UNPROCESSABLE_ENTITY,
        "PDF_HASH_MISMATCH",
    );

    // Voiding is a one-way door.
    let voided = void_lot(&state, &actor, &lot_code, "customs hold: document mismatch")
        .await
        .expect("void lot");
    assert_eq!(voided.status, "VOIDED");
    assert_eq!(voided.previous_status, "ACTIVE");

    let second_void = void_lot(&state, &actor, &lot_code, "try again")
        .await
        .unwrap_err();
    assert_api_error(
        &second_void,
        http::StatusCode::CONFLICT,
        "LOT_VOIDED_IRREVERSIBLE",
    );

    let export = export_decision(&state, &actor, &lot_code, ExportDecision::Approve, None)
        .await
        .unwrap_err();
    assert_api_error(
        &export,
        http::StatusCode::CONFLICT,
        "LOT_VOIDED_IRREVERSIBLE",
    );

    // Signed offline revisions for a voided lot are refused before insertion.
    let rev1 = revision_payload(
        &lot_code,
        1,
        Some(&rev_hash),
        &sha,
        unique_pdf.len() as i64,
        "HOLD",
    );
    let revision_err = process_push(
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
    .unwrap_err();
    assert_api_error(
        &revision_err,
        http::StatusCode::CONFLICT,
        "LOT_VOIDED_IRREVERSIBLE",
    );

    // The database trigger blocks a direct "unvoid" even if the application
    // layer were bypassed.
    let direct = sqlx::query("UPDATE lots SET status = 'ACTIVE' WHERE lot_code = $1")
        .bind(&lot_code)
        .execute(&state.db)
        .await;
    assert!(
        direct.is_err(),
        "VOIDED must be terminal at the database layer"
    );

    let (status, voided_at): (String, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as("SELECT status, voided_at FROM lots WHERE lot_code = $1")
            .bind(&lot_code)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(status, "VOIDED");
    assert!(voided_at.is_some());

    // Public verification reports the void, not merely a hash match.
    let after_void = verify_pdf_hash(&state, &sha, Some(&lot_code))
        .await
        .unwrap();
    assert_eq!(after_void.status, "VOIDED");

    let audits: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM audit_logs
        WHERE chain_id = 'core'
          AND event_type = 'LOT_VOIDED'
          AND entity_ref = $1
        "#,
    )
    .bind(&lot_code)
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(
        audits, 1,
        "one successful void must be audited exactly once"
    );

    let verification = mineraproof_backend::services::audit_chain::verify_chain(&state.db, "core")
        .await
        .unwrap();
    assert!(verification.valid, "{}", verification.message);

    // The genesis constant is imported for clarity in this suite as well.
    assert_eq!(GENESIS_HASH.len(), 64);
}

#[tokio::test]
async fn portal_registration_and_revision_history_stay_in_sync() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::LabAuditor, true, None, 0).await;
    let actor = actor_for(&passport);
    let signing = passport.signing.as_ref().unwrap();
    let lot_code = unique_lot_code("PORTAL-HIST");

    let pdf = format!("%PDF-1.7\n% {lot_code}\n%%EOF\n").into_bytes();
    let sha = pdf_sha(&pdf);
    let rev0 = revision_payload(&lot_code, 0, None, &sha, pdf.len() as i64, "ACTIVE");
    let accepted = apply_revision(
        &state,
        &actor,
        rev0.clone(),
        &sign_payload(signing, &rev0),
        Uuid::now_v7(),
        None,
    )
    .await
    .expect("signed revision 0 accepted");
    assert_eq!(accepted.rev_no, 0);

    let portal_sha = pdf_sha(b"%PDF-1.7\n% portal-attested revision\n%%EOF\n");
    let portal = apply_portal_revision(
        &state,
        &actor,
        &lot_code,
        &portal_sha,
        64,
        true,
        Uuid::now_v7(),
    )
    .await
    .expect("portal revision accepted");
    assert_eq!(portal.rev_no, 1);
    assert_eq!(portal.pdf_sha256, portal_sha);

    let history = list_revisions(&state, &lot_code)
        .await
        .expect("revision history");
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].rev_no, 1);
    assert_eq!(history[0].pdf_sha256, portal_sha);
    assert_eq!(history[1].rev_no, 0);
    assert_eq!(history[1].pdf_sha256, sha);

    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE chain_id = 'core' AND event_type = 'LOT_PORTAL_REVISION_ACCEPTED' AND entity_ref = $1",
    )
    .bind(&lot_code)
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(audited, 1);
}

#[tokio::test]
async fn public_pdf_lookup_accepts_anonymous_requests() {
    let state = test_state().await;
    let app = mineraproof_backend::build_router(state.clone());
    let digest = "b".repeat(64);

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/verify/pdf-hash")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "pdfSha256": digest }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), http::StatusCode::OK);
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let verdict: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(verdict["status"], "TAMPERED");
    assert_eq!(verdict["pdfSha256"], digest);
}
