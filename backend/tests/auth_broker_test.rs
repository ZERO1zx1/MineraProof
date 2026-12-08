mod common;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use common::*;
use mineraproof_backend::crypto::ed25519::sign_message;
use mineraproof_backend::middleware::rbac::Role;
use mineraproof_backend::services::auth_broker::{approve, consume_ticket, create_challenge};
use mineraproof_backend::services::session_service::{
    create_session, list_sessions, rotate_refresh,
};

fn approval_signature(
    signing: &ed25519_dalek::SigningKey,
    jti: uuid::Uuid,
    nonce_b64: &str,
    match_code: &str,
) -> String {
    let mut message = Vec::new();
    message.extend_from_slice(jti.to_string().as_bytes());
    message.extend_from_slice(&URL_SAFE_NO_PAD.decode(nonce_b64).unwrap());
    message.extend_from_slice(match_code.as_bytes());
    sign_message(signing, &message)
}

#[tokio::test]
async fn qr_login_needs_the_desktop_code_and_consumes_the_ticket_once() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::Operator, true, None, 0).await;
    let signing = passport.signing.as_ref().unwrap();

    let challenge = create_challenge(&state, "DESKTOP", Some("desktop-fp".into()))
        .await
        .expect("create challenge");
    assert_eq!(challenge.ttl_seconds, 60);
    assert!(!challenge.match_code.is_empty());

    // A wrong human code never consumes the challenge.
    let wrong = if challenge.match_code == "000" {
        "001"
    } else {
        "000"
    };
    let err = approve(
        &state,
        passport.id,
        Role::Operator,
        challenge.jti,
        wrong,
        "not-a-signature",
    )
    .await
    .unwrap_err();
    assert_api_error(
        &err,
        http::StatusCode::UNPROCESSABLE_ENTITY,
        "MATCH_CODE_MISMATCH",
    );

    let signature = approval_signature(
        signing,
        challenge.jti,
        &challenge.nonce_b64,
        &challenge.match_code,
    );
    let ticket = approve(
        &state,
        passport.id,
        Role::Operator,
        challenge.jti,
        &challenge.match_code,
        &signature,
    )
    .await
    .expect("approve challenge");

    let row = consume_ticket(&state, &ticket)
        .await
        .expect("first ticket use succeeds");
    assert_eq!(row.passport_id, Some(passport.id));
    assert_eq!(row.target_client, "DESKTOP");

    let replay = consume_ticket(&state, &ticket).await.unwrap_err();
    assert_api_error(&replay, http::StatusCode::UNAUTHORIZED, "TICKET_INVALID");

    // Expired challenges are rejected even with a valid signature.
    let expired = create_challenge(&state, "WEB", None)
        .await
        .expect("create second challenge");
    sqlx::query(
        "UPDATE login_challenges SET expires_at = NOW() - INTERVAL '1 second' WHERE jti = $1",
    )
    .bind(expired.jti)
    .execute(&state.db)
    .await
    .unwrap();
    let signature = approval_signature(
        signing,
        expired.jti,
        &expired.nonce_b64,
        &expired.match_code,
    );
    let err = approve(
        &state,
        passport.id,
        Role::Operator,
        expired.jti,
        &expired.match_code,
        &signature,
    )
    .await
    .unwrap_err();
    assert_api_error(&err, http::StatusCode::CONFLICT, "CHALLENGE_EXPIRED");
}

#[tokio::test]
async fn refresh_reuse_revokes_every_session_in_the_family() {
    let state = test_state().await;
    let org_id = seed_org(&state.db).await;
    let passport = seed_passport(&state.db, org_id, Role::LabAuditor, true, None, 0).await;

    let first = create_session(&state, passport.id, "MOBILE", "test phone")
        .await
        .expect("create session");
    let rotated = rotate_refresh(&state, &first.refresh_token)
        .await
        .expect("first rotation");
    assert_eq!(rotated.session_id, first.session_id);
    assert_ne!(rotated.refresh_token, first.refresh_token);

    // Replaying the consumed refresh token is treated as theft.
    let replay = rotate_refresh(&state, &first.refresh_token)
        .await
        .unwrap_err();
    assert_api_error(
        &replay,
        http::StatusCode::UNAUTHORIZED,
        "REFRESH_REUSE_DETECTED",
    );

    // The token created by the legitimate rotation is revoked as well.
    let after_burn = rotate_refresh(&state, &rotated.refresh_token)
        .await
        .unwrap_err();
    assert_eq!(after_burn.status(), http::StatusCode::UNAUTHORIZED);

    let sessions = list_sessions(&state, passport.id, rotated.session_id)
        .await
        .expect("list sessions");
    assert_eq!(sessions.len(), 1);
    assert!(
        sessions[0].revoked_at.is_some(),
        "all sessions for the passport must be revoked after refresh reuse"
    );
    assert!(sessions[0].current);
}
