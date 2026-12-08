#![allow(dead_code)]

use chrono::Utc;
use mineraproof_backend::{
    config::Config,
    crypto::ed25519::{sha256_hex, sign_canonical},
    error::AppError,
    middleware::{
        auth_jwt::{AuthUser, Claims},
        rbac::Role,
    },
    state::AppState,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

/// Small, structurally valid PDF used by the integration tests.
pub const CLEAN_PDF: &[u8] =
    b"%PDF-1.7\n1 0 obj << /Type /Catalog >> endobj\ntrailer <<>>\n%%EOF\n";

pub fn database_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .unwrap_or_else(|_| {
            "postgres://postgres:postgres@127.0.0.1:55432/mineraproof_test".to_string()
        })
}

fn test_kek() -> [u8; 32] {
    let mut key = [0u8; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(7).wrapping_add(3);
    }
    key
}

fn test_jwt_seed() -> [u8; 32] {
    let mut seed = [0u8; 32];
    for (index, byte) in seed.iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(11).wrapping_add(5);
    }
    seed
}

/// Build a fresh state for each test. SQLx pools are bound to the Tokio runtime
/// that created them, so sharing one across independent `#[tokio::test]`
/// runtimes would fail when the first runtime shuts down.
pub async fn test_state() -> AppState {
    let config = Config::for_test(database_url(), test_kek(), test_jwt_seed());
    mineraproof_backend::build_state(config)
        .await
        .expect("test PostgreSQL must be reachable; is docker compose up?")
}

pub async fn seed_org(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO organizations (id, name, org_pubkey) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(format!("Integration Test Org {id}"))
        .bind(vec![0x11u8; 32])
        .execute(pool)
        .await
        .expect("insert organization");
    id
}

#[derive(Clone)]
pub struct TestPassport {
    pub id: Uuid,
    pub org_id: Uuid,
    pub role: Role,
    pub signing: Option<ed25519_dalek::SigningKey>,
}

/// Seed a passport. When `with_device` is true a fresh Ed25519 device key is
/// generated, stored and returned so tests can sign canonical revisions.
pub async fn seed_passport(
    pool: &PgPool,
    org_id: Uuid,
    role: Role,
    with_device: bool,
    nfc_uid: Option<&[u8]>,
    nfc_last_ctr: i64,
) -> TestPassport {
    let id = Uuid::now_v7();
    let signing = if with_device {
        Some(ed25519_dalek::SigningKey::generate(&mut rand::rngs::OsRng))
    } else {
        None
    };
    let device_pubkey = signing
        .as_ref()
        .map(|key| key.verifying_key().to_bytes().to_vec());

    sqlx::query(
        r#"
        INSERT INTO passports
            (id, org_id, full_name, role, contract_no, nfc_uid, nfc_last_ctr,
             device_pubkey, status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'ACTIVE')
        "#,
    )
    .bind(id)
    .bind(org_id)
    .bind(format!("Test Employee {id}"))
    .bind(role.as_str())
    .bind(format!("CONTRACT-{id}"))
    .bind(nfc_uid.map(|uid| uid.to_vec()))
    .bind(nfc_last_ctr)
    .bind(device_pubkey)
    .execute(pool)
    .await
    .expect("insert passport");

    TestPassport {
        id,
        org_id,
        role,
        signing,
    }
}

pub fn actor_for(passport: &TestPassport) -> AuthUser {
    let now = Utc::now().timestamp() as usize;
    let session_id = Uuid::now_v7();
    AuthUser {
        passport_id: passport.id,
        session_id,
        org_id: passport.org_id,
        role: passport.role,
        client_type: "DESKTOP".to_string(),
        claims: Claims {
            sub: passport.id.to_string(),
            sid: session_id.to_string(),
            org: passport.org_id.to_string(),
            role: passport.role.as_str().to_string(),
            client_type: "DESKTOP".to_string(),
            iss: "mineraproof-test".to_string(),
            aud: "mineraproof-test-clients".to_string(),
            iat: now,
            exp: now + 3_600,
            jti: Some(Uuid::now_v7().to_string()),
        },
    }
}

pub fn unique_lot_code(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::now_v7())
}

pub fn random_uid() -> [u8; 7] {
    let uuid = Uuid::now_v7();
    let bytes = uuid.as_bytes();
    [
        0x04, bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5],
    ]
}

/// Canonical revision payload accepted by `RevisionPayload`.
pub fn revision_payload(
    lot_code: &str,
    rev_no: i32,
    parent_hash: Option<&str>,
    pdf_sha256: &str,
    pdf_bytes: i64,
    status: &str,
) -> Value {
    json!({
        "lotCode": lot_code,
        "revNo": rev_no,
        "parentHash": parent_hash,
        "pdfSha256": pdf_sha256,
        "pdfBytes": pdf_bytes,
        "eofClean": true,
        "recordedAt": Utc::now(),
        "status": status,
        "netWmt": "24.500",
        "truckPlate": "TEST-1234",
        "data": {"source": "integration-test"}
    })
}

pub fn sign_payload(signing: &ed25519_dalek::SigningKey, payload: &Value) -> String {
    sign_canonical(signing, payload).expect("canonical payload must be signable")
}

pub fn pdf_sha(pdf: &[u8]) -> String {
    sha256_hex(pdf)
}

pub fn assert_api_error(err: &AppError, expected_status: http::StatusCode, expected_code: &str) {
    assert_eq!(
        err.status(),
        expected_status,
        "unexpected error status for {}: {err:?}",
        err.code()
    );
    assert_eq!(err.code(), expected_code, "unexpected error code: {err:?}");
}
