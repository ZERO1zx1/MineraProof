use crate::crypto::ed25519::constant_time_eq;
use crate::crypto::kms_envelope;
use crate::crypto::ntag424_cmac::{self, decode_cmac, MAX_COUNTER};
use crate::error::AppError;
use crate::services::audit_chain::{append, AuditEvent};
use crate::state::AppState;
use uuid::Uuid;

/// AAD binding so a wrapped `K_sdm` cannot be moved between passports by a
/// database-level attacker.
pub fn passport_key_aad(passport_id: Uuid) -> Vec<u8> {
    let mut aad = b"mineraproof/nfc-key/passport/".to_vec();
    aad.extend_from_slice(passport_id.as_bytes());
    aad
}

#[derive(Debug, sqlx::FromRow)]
struct NfcRow {
    passport_id: Uuid,
    nfc_uid: Option<Vec<u8>>,
    k_sdm_enc: Option<Vec<u8>>,
    nonce: Option<Vec<u8>>,
    passport_status: String,
}

/// USB PC/SC reader login: the UID identifies the passport, then the CMAC and
/// monotonic counter are verified atomically.
pub async fn verify_by_uid(
    state: &AppState,
    uid: &[u8],
    ctr: u32,
    cmac_b64: &str,
) -> Result<Uuid, AppError> {
    let row = sqlx::query_as::<_, NfcRow>(
        r#"
        SELECT p.id AS passport_id,
               p.nfc_uid,
               k.k_sdm_enc,
               k.nonce,
               p.status AS passport_status
        FROM passports p
        LEFT JOIN nfc_keys k ON k.passport_id = p.id
        WHERE p.nfc_uid = $1
        "#,
    )
    .bind(uid)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("NFC_UID_UNKNOWN", "this NFC UID is not enrolled"))?;

    let cmac = decode_cmac(cmac_b64)?;
    let passport_id = row.passport_id;
    consume(state, row, uid, ctr, &cmac).await?;
    Ok(passport_id)
}

/// Mobile flow: the authenticated passport must also present its own chip.
pub async fn verify_for_passport(
    state: &AppState,
    passport_id: Uuid,
    uid: &[u8],
    ctr: u32,
    cmac_b64: &str,
) -> Result<(), AppError> {
    let row = sqlx::query_as::<_, NfcRow>(
        r#"
        SELECT p.id AS passport_id,
               p.nfc_uid,
               k.k_sdm_enc,
               k.nonce,
               p.status AS passport_status
        FROM passports p
        LEFT JOIN nfc_keys k ON k.passport_id = p.id
        WHERE p.id = $1
        "#,
    )
    .bind(passport_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("PASSPORT_NOT_FOUND", "passport does not exist"))?;

    let cmac = decode_cmac(cmac_b64)?;
    consume(state, row, uid, ctr, &cmac).await
}

async fn consume(
    state: &AppState,
    row: NfcRow,
    uid: &[u8],
    ctr: u32,
    cmac: &[u8],
) -> Result<(), AppError> {
    if ctr > MAX_COUNTER {
        return Err(AppError::unprocessable(
            "INVALID_NFC_COUNTER",
            "NTAG 424 counter must fit in 3 bytes",
        ));
    }
    if row.passport_status != "ACTIVE" {
        return Err(AppError::forbidden(
            "PASSPORT_REVOKED",
            "passport is not active",
        ));
    }
    if ntag424_cmac::UID_LEN != uid.len() {
        return Err(AppError::unprocessable(
            "INVALID_NFC_UID",
            "NTAG 424 UID must be 7 bytes",
        ));
    }
    match row.nfc_uid.as_deref() {
        Some(bound) if constant_time_eq(bound, uid) => {}
        Some(_) => {
            return Err(AppError::unprocessable(
                "NFC_UID_MISMATCH",
                "presented UID does not match the enrolled chip",
            ))
        }
        None => {
            return Err(AppError::unprocessable(
                "NFC_UID_NOT_ENROLLED",
                "passport has no enrolled NFC chip",
            ))
        }
    }

    let (Some(ciphertext), Some(nonce)) = (row.k_sdm_enc.as_deref(), row.nonce.as_deref()) else {
        return Err(AppError::unprocessable(
            "NFC_KEY_MISSING",
            "passport has no provisioned NTAG 424 key",
        ));
    };
    let key = kms_envelope::unwrap(
        &state.cfg.kms_kek_secret,
        ciphertext,
        nonce,
        &passport_key_aad(row.passport_id),
    )?;
    if key.len() != 16 {
        return Err(AppError::internal("unwrapped K_sdm has an invalid length"));
    }

    if !ntag424_cmac::verify_cmac(&key, uid, ctr, cmac)? {
        let event = AuditEvent::new(
            "NFC_CMAC_FAILED",
            Some(row.passport_id.to_string()),
            serde_json::json!({
                "passport_id": row.passport_id,
                "ctr": ctr,
            }),
        )
        .chain("security");
        if let Err(err) = append(&state.db, &event).await {
            tracing::error!(error = %err, "failed to append NFC CMAC failure audit event");
        }
        return Err(AppError::unprocessable(
            "INVALID_NFC_CMAC",
            "NTAG 424 AES-128-CMAC verification failed",
        ));
    }

    // Atomic anti-cloning gate. The row is updated only if the presented
    // counter is strictly newer than the last one recorded by the server.
    let updated = sqlx::query(
        r#"
        UPDATE passports
        SET nfc_last_ctr = $1, updated_at = NOW()
        WHERE id = $2 AND nfc_last_ctr < $1 AND status = 'ACTIVE'
        "#,
    )
    .bind(ctr as i64)
    .bind(row.passport_id)
    .execute(&state.db)
    .await?;

    if updated.rows_affected() == 0 {
        let event = AuditEvent::new(
            "CLONED_CHIP_DETECTED",
            Some(row.passport_id.to_string()),
            serde_json::json!({
                "passport_id": row.passport_id,
                "presented_ctr": ctr,
                "reason": "counter was not strictly increasing (replay or cloned chip)",
            }),
        )
        .chain("security");
        if let Err(err) = append(&state.db, &event).await {
            tracing::error!(error = %err, "failed to append cloned-chip audit event");
        }
        return Err(AppError::unprocessable(
            "CLONED_CHIP_DETECTED",
            "NFC counter replay detected; possible cloned NTAG 424 chip",
        ));
    }

    Ok(())
}

/// Wrap and persist a new K_sdm for a passport. Called during mobile binding.
pub async fn provision_key(
    state: &AppState,
    passport_id: Uuid,
    k_sdm: &[u8],
    key_version: i32,
) -> Result<(), AppError> {
    if k_sdm.len() != 16 {
        return Err(AppError::bad_request(
            "INVALID_K_SDM",
            "K_sdm must be exactly 16 bytes",
        ));
    }
    let wrapped = kms_envelope::wrap(
        &state.cfg.kms_kek_secret,
        k_sdm,
        &passport_key_aad(passport_id),
    )?;

    sqlx::query(
        r#"
        INSERT INTO nfc_keys (passport_id, k_sdm_enc, nonce, key_version)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (passport_id) DO UPDATE
        SET k_sdm_enc = EXCLUDED.k_sdm_enc,
            nonce = EXCLUDED.nonce,
            key_version = EXCLUDED.key_version
        "#,
    )
    .bind(passport_id)
    .bind(&wrapped.ciphertext)
    .bind(&wrapped.nonce)
    .bind(key_version.max(1))
    .execute(&state.db)
    .await?;
    Ok(())
}
