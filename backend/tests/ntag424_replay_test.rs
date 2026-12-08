mod common;

use base64::{engine::general_purpose::STANDARD, Engine};
use common::*;
use mineraproof_backend::crypto::ntag424_cmac::compute_cmac;
use mineraproof_backend::services::nfc_service;

const K_SDM: [u8; 16] = [0x2b; 16];

#[tokio::test]
async fn replaying_a_consumed_counter_is_detected_as_a_cloned_chip() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::ERROR)
        .try_init();
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let uid = random_uid();
    let passport = seed_passport(
        &state.db,
        org_id,
        mineraproof_backend::middleware::rbac::Role::LabAuditor,
        false,
        Some(&uid),
        10,
    )
    .await;

    nfc_service::provision_key(&state, passport.id, &K_SDM, 1)
        .await
        .expect("provision wrapped K_sdm");

    // First presentation of counter 11 succeeds and advances the server state.
    let cmac_11 = compute_cmac(&K_SDM, &uid, 11).unwrap();
    nfc_service::verify_by_uid(&state, &uid, 11, &STANDARD.encode(cmac_11))
        .await
        .expect("counter 11 is fresh");

    let stored: i64 = sqlx::query_scalar("SELECT nfc_last_ctr FROM passports WHERE id = $1")
        .bind(passport.id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(stored, 11);

    // Replaying the exact same, cryptographically valid CMAC must be rejected:
    // the CMAC is authentic, but the counter is not strictly increasing.
    let replay = nfc_service::verify_by_uid(&state, &uid, 11, &STANDARD.encode(cmac_11))
        .await
        .unwrap_err();
    assert_api_error(
        &replay,
        http::StatusCode::UNPROCESSABLE_ENTITY,
        "CLONED_CHIP_DETECTED",
    );

    // Going backwards is equally impossible.
    let cmac_9 = compute_cmac(&K_SDM, &uid, 9).unwrap();
    let backwards = nfc_service::verify_by_uid(&state, &uid, 9, &STANDARD.encode(cmac_9))
        .await
        .unwrap_err();
    assert_api_error(
        &backwards,
        http::StatusCode::UNPROCESSABLE_ENTITY,
        "CLONED_CHIP_DETECTED",
    );

    // A genuinely newer counter is accepted.
    let cmac_12 = compute_cmac(&K_SDM, &uid, 12).unwrap();
    nfc_service::verify_by_uid(&state, &uid, 12, &STANDARD.encode(cmac_12))
        .await
        .expect("counter 12 is fresh");

    // The security chain must still verify and must contain the clone alerts.
    let verification =
        mineraproof_backend::services::audit_chain::verify_chain(&state.db, "security")
            .await
            .expect("read security chain");
    assert!(
        verification.valid,
        "security audit chain is broken: {}",
        verification.message
    );

    let alerts: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM audit_logs
        WHERE chain_id = 'security'
          AND event_type = 'CLONED_CHIP_DETECTED'
          AND entity_ref = $1
        "#,
    )
    .bind(passport.id.to_string())
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert!(
        alerts >= 2,
        "expected replay and backwards-counter alerts, saw {alerts}"
    );
}

#[tokio::test]
async fn a_forged_cmac_never_advances_the_counter() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let uid = random_uid();
    let passport = seed_passport(
        &state.db,
        org_id,
        mineraproof_backend::middleware::rbac::Role::Weighbridge,
        false,
        Some(&uid),
        5,
    )
    .await;

    nfc_service::provision_key(&state, passport.id, &K_SDM, 1)
        .await
        .expect("provision wrapped K_sdm");

    // Correct MAC construction with the wrong key: the reader was cloned but
    // cannot produce a valid CMAC.
    let forged = compute_cmac(&[0x44; 16], &uid, 6).unwrap();
    let err = nfc_service::verify_by_uid(&state, &uid, 6, &STANDARD.encode(forged))
        .await
        .unwrap_err();
    assert_api_error(
        &err,
        http::StatusCode::UNPROCESSABLE_ENTITY,
        "INVALID_NFC_CMAC",
    );

    let stored: i64 = sqlx::query_scalar("SELECT nfc_last_ctr FROM passports WHERE id = $1")
        .bind(passport.id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(stored, 5, "failed CMACs must not consume a counter value");

    // The legitimate chip with counter 6 still works afterwards.
    let genuine = compute_cmac(&K_SDM, &uid, 6).unwrap();
    nfc_service::verify_by_uid(&state, &uid, 6, &STANDARD.encode(genuine))
        .await
        .expect("genuine counter 6 accepted");
}
