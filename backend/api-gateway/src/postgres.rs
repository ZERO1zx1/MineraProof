use axum::{Json, http::StatusCode};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use mineraproof_messenger_service::{AlertChannel, escalation_plan};
use mineraproof_trust_core::{
    Envelope, canonicalize, decrypt_aes256_gcm, encrypt_aes256_gcm, sha256_hex,
    verify_passport_signature,
};
use rand::TryRngCore;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use super::ntag;
use super::{
    ApiConfig, ApiError, AuthContext, CreateLotRequest, LotRecord, PublicPassportDto,
    SyncPushRequest, UserRole,
};

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub(crate) async fn verify_ntag_sun(
    pool: &PgPool,
    kms_kek: &[u8; 32],
    code_or_license: &str,
    uid_text: &str,
    counter_text: &str,
    cmac_text: &str,
) -> Result<(), ApiError> {
    let uid_hex = uid_text.trim().to_ascii_uppercase();
    let counter_hex = counter_text.trim().to_ascii_uppercase();
    let cmac_hex = cmac_text.trim().to_ascii_uppercase();
    let uid: [u8; 7] = hex::decode(&uid_hex)
        .map_err(|_| ApiError::unprocessable("NTAG_SDM_INVALID_UID"))?
        .try_into()
        .map_err(|_| ApiError::unprocessable("NTAG_SDM_INVALID_UID"))?;
    let counter_bytes: [u8; 3] = hex::decode(&counter_hex)
        .map_err(|_| ApiError::unprocessable("NTAG_SDM_INVALID_COUNTER"))?
        .try_into()
        .map_err(|_| ApiError::unprocessable("NTAG_SDM_INVALID_COUNTER"))?;
    let received: [u8; 8] = hex::decode(&cmac_hex)
        .map_err(|_| ApiError::unprocessable("NTAG_SDM_INVALID_CMAC"))?
        .try_into()
        .map_err(|_| ApiError::unprocessable("NTAG_SDM_INVALID_CMAC"))?;
    let counter = u32::from_le_bytes([counter_bytes[0], counter_bytes[1], counter_bytes[2], 0]);
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        r#"select k.key_ciphertext,k.key_nonce_12b,k.profile,k.last_read_ctr
           from public.ntag_sdm_keys k
           join public.lots l on upper(l.seal_uid_ntag424)=k.uid_hex
           where k.uid_hex=$1 and k.active and (l.lot_code=$2 or l.mv_license=$2)
           for update of k"#,
    )
    .bind(&uid_hex)
    .bind(code_or_license)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "NTAG_TAG_NOT_PROVISIONED",
            json!({"fallback":"SCAN_SIGNED_QR"}),
        )
    })?;
    let last_counter: i32 = row.try_get("last_read_ctr").map_err(ApiError::internal)?;
    if last_counter >= 0 && counter <= u32::try_from(last_counter).unwrap_or(0) {
        return Err(ApiError::conflict("NTAG_REPLAY_DETECTED"));
    }
    let profile: String = row.try_get("profile").map_err(ApiError::internal)?;
    if profile != "PLAIN_UID_COUNTER_EMPTY_INPUT" {
        return Err(ApiError::unprocessable("NTAG_SDM_PROFILE_UNSUPPORTED"));
    }
    let nonce: [u8; 12] = row
        .try_get::<Vec<u8>, _>("key_nonce_12b")
        .map_err(ApiError::internal)?
        .try_into()
        .map_err(|_| ApiError::internal("invalid NTAG key nonce"))?;
    let ciphertext: Vec<u8> = row.try_get("key_ciphertext").map_err(ApiError::internal)?;
    let plaintext = decrypt_aes256_gcm(
        &Envelope { nonce, ciphertext },
        kms_kek,
        &json!({"uid":uid_hex,"profile":profile}),
    )
    .map_err(ApiError::internal)?;
    let file_key: [u8; 16] = plaintext
        .try_into()
        .map_err(|_| ApiError::internal("invalid decrypted NTAG key length"))?;
    ntag::verify_plain_sdm(&file_key, &uid, &counter_bytes, b"", &received)?;
    sqlx::query("update public.ntag_sdm_keys set last_read_ctr=$2 where uid_hex=$1")
        .bind(&uid_hex)
        .bind(i32::try_from(counter).map_err(ApiError::internal)?)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(())
}

struct SealedRevision {
    revision_id: Uuid,
    wrapped_dek: Vec<u8>,
    payload_nonce: Vec<u8>,
    ciphertext: Vec<u8>,
    aad: Value,
    ciphertext_uri: String,
}

pub(crate) async fn public_passport(
    pool: &PgPool,
    code_or_license: &str,
) -> Result<PublicPassportDto, ApiError> {
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    // Use one snapshot so the public passport cannot report a pre-void status
    // with post-void evidence (or vice versa) during a concurrent BLOCK.
    sqlx::query("set transaction isolation level repeatable read read only")
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    let lot = fetch_lot(&mut *tx, None, Some(code_or_license)).await?;
    let mut passport = PublicPassportDto::from(&lot);
    let backed_by_signed_report: bool = sqlx::query_scalar(
        r#"select exists(
             select 1 from public.lot_revisions active
             join public.lot_assay_reports ar on ar.lot_id=active.lot_id
             join public.lot_revisions issued on issued.lot_id=ar.lot_id and issued.rev_num=ar.rev_num
             where active.lot_id=$1 and active.rev_num=$2 and issued.rev_num<=active.rev_num
                 and issued.lab_pdf_sha256=active.lab_pdf_sha256 and issued.lab_sig=active.lab_sig
                 and active.state='ANCHORED_EFFECTIVE'
                 and issued.state in ('ANCHORED_EFFECTIVE','SUPERSEDED')
           )"#,
    ).bind(lot.id).bind(i32::try_from(lot.effective_revision).map_err(ApiError::internal)?)
    .fetch_one(&mut *tx).await.map_err(ApiError::internal)?;
    if !backed_by_signed_report {
        passport.lab_pdf_sha256 = None;
    }
    if let Some(revocation) =
        sqlx::query("select status,tx_hash,chain_id from public.chain_revocations where lot_id=$1")
            .bind(lot.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(ApiError::internal)?
    {
        let status: String = revocation.try_get("status").map_err(ApiError::internal)?;
        // A void intent is immediately effective locally, irrespective of the
        // status of the chain or the confirmation worker.
        passport.status = "VOIDED".to_owned();
        passport.lab_pdf_sha256 = None;
        if status == "CONFIRMED" {
            passport.revocation_tx_hash =
                revocation.try_get("tx_hash").map_err(ApiError::internal)?;
            passport.revocation_chain_id =
                revocation.try_get("chain_id").map_err(ApiError::internal)?;
        }
        passport.revocation_anchor_status = Some(status);
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(passport)
}

/// Public, previously issued PDF commitments only. Never include drafts,
/// download URLs, signer identities, device coordinates or commercial fields.
pub(crate) async fn public_pdf_revisions(pool: &PgPool, code: &str) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        r#"with lot as (
                select id,lot_code,status,effective_revision
                from public.lots where lot_code=$1 or mv_license=$1
                order by (lot_code=$1) desc,created_at desc,id limit 1
            )
            select lot.lot_code, evidence.rev_num, evidence.sha256, evidence.public_state
            from lot
            left join public.lot_revisions effective
              on effective.lot_id=lot.id and effective.rev_num=lot.effective_revision
            left join lateral (
                select r.rev_num,r.lab_pdf_sha256::text as sha256,
                       case
                         when r.state='REVOKED' then 'VOID'
                         when lot.status='VOIDED' and r.lab_pdf_sha256=effective.lab_pdf_sha256
                              and r.lab_sig=effective.lab_sig then 'VOID'
                         when r.lab_pdf_sha256=effective.lab_pdf_sha256 and r.lab_sig=effective.lab_sig
                              and effective.state='ANCHORED_EFFECTIVE' and lot.status<>'DISPUTED'
                           then 'VERIFIED'
                         when r.state='SUPERSEDED' or r.rev_num<lot.effective_revision then 'SUPERSEDED'
                         else 'NOT_CURRENT'
                       end as public_state
                from public.lot_assay_reports ar
                join public.lot_revisions r on r.lot_id=ar.lot_id and r.rev_num=ar.rev_num
                where r.lot_id=lot.id and r.lab_pdf_sha256 is not null and r.lab_sig is not null
                   and r.state in ('ANCHORED_EFFECTIVE','SUPERSEDED','REVOKED')
                order by (r.lab_pdf_sha256=effective.lab_pdf_sha256 and r.lab_sig=effective.lab_sig)
                  desc nulls last, r.rev_num desc
                limit 101
            ) evidence on true
            order by (evidence.public_state in ('VERIFIED','VOID')) desc nulls last,evidence.rev_num desc"#,
    )
    .bind(code)
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?;
    let first = rows
        .first()
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    let lot_code: String = first.try_get("lot_code").map_err(ApiError::internal)?;
    let mut items = Vec::new();
    for row in rows.iter().take(100) {
        let revision: Option<i32> = row.try_get("rev_num").map_err(ApiError::internal)?;
        if let Some(revision) = revision {
            items.push(json!({
                "revision": revision,
                "sha256": row.try_get::<String,_>("sha256").map_err(ApiError::internal)?,
                "state": row.try_get::<String,_>("public_state").map_err(ApiError::internal)?,
            }));
        }
    }
    Ok(json!({"lotCode":lot_code,"items":items,"truncated":rows.len()>100}))
}

pub(crate) async fn get_lot(
    pool: &PgPool,
    id: Uuid,
    auth: &AuthContext,
) -> Result<Value, ApiError> {
    assert_lot_access(pool, id, auth).await?;
    let lot = fetch_lot(pool, Some(id), None).await?;
    let mut value = serde_json::to_value(&lot).map_err(ApiError::internal)?;
    let object = value.as_object_mut().expect("lot serializes as object");
    if matches!(
        auth.role,
        UserRole::Driver | UserRole::EnergyProvider | UserRole::LabAuditor
    ) {
        object.remove("commercial_price_enc");
    }
    if auth.role != UserRole::SecurityAdmin && auth.org_id != lot.org_id {
        object.remove("driver_full_name");
        object.remove("vehicle_plate");
    }
    Ok(value)
}

/// Enforces the same tenant/assignment boundary for every direct lot endpoint.
/// The API connects as the database owner in some deployments, so PostgreSQL
/// RLS cannot be the only authorization layer.
pub(crate) async fn assert_lot_access(
    pool: &PgPool,
    lot_id: Uuid,
    auth: &AuthContext,
) -> Result<(), ApiError> {
    let actor_id = Uuid::parse_str(&auth.user_id).ok();
    let org_id = Uuid::parse_str(&auth.org_id).ok();
    let allowed: bool = sqlx::query_scalar(
        r#"select exists(
             select 1 from public.lots l
             where l.id=$1 and (
               $2='SECURITY_ADMIN'
               or ($2='MINE_OPERATOR' and l.org_id=$3)
               or ($2='DRIVER' and l.driver_user_id=$4)
               or ($2='CUSTOMS_BUYER' and exists(
                    select 1 from public.lot_contracts c
                    where c.lot_id=l.id and c.buyer_org_id=$3
               ))
               or ($2 in ('ENERGY_PROVIDER','LAB_AUDITOR') and exists(
                    select 1 from public.contract_milestones m
                    where m.lot_id=l.id and m.assigned_role::text=$2
                      and m.assigned_user_id=$4
               ))
             )
           )"#,
    )
    .bind(lot_id)
    .bind(auth.role.as_str())
    .bind(org_id)
    .bind(actor_id)
    .fetch_one(pool)
    .await
    .map_err(ApiError::internal)?;
    if !allowed {
        return Err(ApiError::forbidden("LOT_NOT_VISIBLE"));
    }
    Ok(())
}

pub(crate) async fn assert_milestone_assignment(
    pool: &PgPool,
    lot_id: Uuid,
    auth: &AuthContext,
    milestone_code: &str,
) -> Result<(), ApiError> {
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let assigned: bool = sqlx::query_scalar(
        r#"select exists(
             select 1
             from public.contract_milestones m
             join public.lot_contracts c on c.id=m.contract_id
             where m.lot_id=$1 and m.milestone_code=$2
               and m.assigned_role::text=$3
               and m.assigned_user_id=$4
               and c.status='ACTIVE'
           )"#,
    )
    .bind(lot_id)
    .bind(milestone_code)
    .bind(auth.role.as_str())
    .bind(actor_id)
    .fetch_one(pool)
    .await
    .map_err(ApiError::internal)?;
    if !assigned {
        return Err(ApiError::forbidden("MILESTONE_NOT_ASSIGNED"));
    }
    Ok(())
}

async fn fetch_lot<'e, E: sqlx::Executor<'e, Database = Postgres>>(
    connection: E,
    id: Option<Uuid>,
    code_or_license: Option<&str>,
) -> Result<LotRecord, ApiError> {
    let row = sqlx::query(
        r#"
        select
          l.id, l.lot_code, l.org_id::text as org_id, l.mv_license,
          coalesce(r.net_weight_t, '0') as net_weight_t,
          l.concession_geojson, l.seal_uid_ntag424,
          l.latest_revision, l.effective_revision, l.status::text as status,
          l.curr_hash::text as curr_hash, r.lab_pdf_sha256::text as lab_pdf_sha256,
          r.irec_cert_id, r.anchor_tx_hash,
          l.driver_user_id::text as driver_user_id, u.full_name as driver_full_name,
          u.vehicle_plate,
          case when l.commercial_price_enc is null then null else encode(l.commercial_price_enc, 'base64') end as commercial_price_enc,
          coalesce((select count(*) from public.contract_milestones m where m.lot_id = l.id and m.status = 'COMPLETED'), 0)::bigint as completed_milestones,
          coalesce((select count(*) from public.contract_milestones m where m.lot_id = l.id), 0)::bigint as total_milestones,
          l.is_synthetic
        from public.lots l
        left join public.lot_revisions r on r.lot_id = l.id and r.rev_num = l.effective_revision
        left join public.users u on u.id = l.driver_user_id
        where ($1::uuid is not null and l.id = $1)
           or ($2::text is not null and (l.lot_code = $2 or l.mv_license = $2))
        order by l.created_at desc
        limit 1
        "#,
    )
    .bind(id)
    .bind(code_or_license)
    .fetch_optional(connection)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;

    Ok(LotRecord {
        id: row.try_get("id").map_err(ApiError::internal)?,
        lot_code: row.try_get("lot_code").map_err(ApiError::internal)?,
        org_id: row.try_get("org_id").map_err(ApiError::internal)?,
        mv_license: row.try_get("mv_license").map_err(ApiError::internal)?,
        net_weight_t: row.try_get("net_weight_t").map_err(ApiError::internal)?,
        concession_geojson: row
            .try_get("concession_geojson")
            .map_err(ApiError::internal)?,
        seal_uid_ntag424: row
            .try_get("seal_uid_ntag424")
            .map_err(ApiError::internal)?,
        latest_revision: i64_to_u64(row.try_get("latest_revision").map_err(ApiError::internal)?)?,
        effective_revision: i64_to_u64(
            row.try_get("effective_revision")
                .map_err(ApiError::internal)?,
        )?,
        status: row.try_get("status").map_err(ApiError::internal)?,
        curr_hash: row.try_get("curr_hash").map_err(ApiError::internal)?,
        lab_pdf_sha256: row.try_get("lab_pdf_sha256").map_err(ApiError::internal)?,
        irec_cert_id: row.try_get("irec_cert_id").map_err(ApiError::internal)?,
        anchor_tx_hash: row.try_get("anchor_tx_hash").map_err(ApiError::internal)?,
        driver_user_id: row.try_get("driver_user_id").map_err(ApiError::internal)?,
        driver_full_name: row
            .try_get("driver_full_name")
            .map_err(ApiError::internal)?,
        vehicle_plate: row.try_get("vehicle_plate").map_err(ApiError::internal)?,
        commercial_price_enc: row
            .try_get("commercial_price_enc")
            .map_err(ApiError::internal)?,
        completed_milestones: i64_to_u32(
            row.try_get("completed_milestones")
                .map_err(ApiError::internal)?,
        )?,
        total_milestones: i64_to_u32(
            row.try_get("total_milestones")
                .map_err(ApiError::internal)?,
        )?,
        is_synthetic: row.try_get("is_synthetic").map_err(ApiError::internal)?,
    })
}

pub(crate) async fn create_lot(
    pool: &PgPool,
    config: &ApiConfig,
    auth: &AuthContext,
    idempotency_key: Uuid,
    request: CreateLotRequest,
    curr_hash: String,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    verify_actor_signature(pool, auth, &request.jcs_payload, &request.mine_sig).await?;
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let org_id = parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    if let Some(cached) = cached_idempotency(&mut tx, actor_id, idempotency_key, &curr_hash).await?
    {
        tx.commit().await.map_err(ApiError::internal)?;
        return Ok((StatusCode::OK, Json(cached)));
    }

    let lot_id = Uuid::new_v4();
    let revision = seal_revision(config, lot_id, 0, org_id, &request.jcs_payload)?;
    let insert = sqlx::query(
        r#"
        insert into public.lots
          (id, lot_code, org_id, mv_license, concession_geojson, seal_uid_ntag424,
           latest_revision, effective_revision, status, curr_hash, is_synthetic)
        values ($1, $2, $3, $4, $5, $6, 0, 0, 'QUEUED_FOR_ANCHOR', $7, false)
        "#,
    )
    .bind(lot_id)
    .bind(&request.lot_code)
    .bind(org_id)
    .bind(&request.mv_license)
    .bind(&request.concession_geojson)
    .bind(&request.seal_uid_ntag424)
    .bind(&curr_hash)
    .execute(&mut *tx)
    .await;
    if let Err(error) = insert {
        if error
            .as_database_error()
            .is_some_and(|db| db.is_unique_violation())
        {
            return Err(ApiError::conflict("DUPLICATE"));
        }
        return Err(ApiError::internal(error));
    }

    insert_revision(
        &mut tx,
        lot_id,
        0,
        GENESIS_HASH,
        &curr_hash,
        &request.net_weight_t,
        None,
        None,
        None,
        None,
        None,
        &request.mine_sig,
        None,
        None,
        None,
        None,
        None,
        "QUEUED_FOR_ANCHOR",
        &revision,
    )
    .await?;
    append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "LOT_CREATED",
        Some(lot_id),
        Some(0),
        "WEB_PORTAL",
        &curr_hash,
        !request.mine_sig.is_empty(),
    )
    .await?;
    let response = json!({"lot_id":lot_id,"rev":0,"curr_hash":curr_hash});
    cache_idempotency(
        &mut tx,
        actor_id,
        idempotency_key,
        201,
        &response,
        &curr_hash,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(response)))
}

pub(crate) async fn sync_push(
    pool: &PgPool,
    config: &ApiConfig,
    auth: &AuthContext,
    request: SyncPushRequest,
) -> Result<(Value, bool), ApiError> {
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let device_public_key = assert_registered_device(pool, auth, request.device_id).await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let mut synced = Vec::new();
    let mut conflicts = Vec::new();

    for mutation in request.mutations {
        validate_sync_binding(request.device_id, &mutation)?;
        verify_device_signature(
            pool,
            auth,
            request.device_id,
            &mutation.jcs_payload,
            &mutation.sig,
        )
        .await?;
        let request_hash =
            sha256_hex(&canonicalize(&mutation.jcs_payload).map_err(ApiError::internal)?);
        if let Some(cached) = cached_idempotency(
            &mut tx,
            request.device_id,
            mutation.idempotency_key,
            &request_hash,
        )
        .await?
        {
            if cached.get("code").and_then(Value::as_str) == Some("SYNC_CONFLICT") {
                conflicts.push(cached);
            } else {
                synced.push(cached);
            }
            continue;
        }

        let row = sqlx::query(
            "select curr_hash::text, latest_revision, org_id, driver_user_id,status::text from public.lots where id = $1 for update",
        )
        .bind(mutation.lot_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        let Some(row) = row else {
            let created = create_offline_genesis(
                config,
                auth,
                request.device_id,
                &device_public_key,
                &mut tx,
                &mutation,
            )
            .await?;
            synced.push(created);
            continue;
        };
        let server_head: String = row.try_get(0).map_err(ApiError::internal)?;
        let server_revision: i32 = row.try_get(1).map_err(ApiError::internal)?;
        let org_id: Uuid = row.try_get(2).map_err(ApiError::internal)?;
        let driver_user_id: Option<Uuid> = row.try_get(3).map_err(ApiError::internal)?;

        let authorized = match auth.role {
            UserRole::MineOperator => Uuid::parse_str(&auth.org_id).ok() == Some(org_id),
            UserRole::Driver => driver_user_id == Some(actor_id),
            _ => false,
        };
        if !authorized {
            return Err(ApiError::forbidden("LOT_NOT_ASSIGNED"));
        }

        let lot_status: String = row.try_get(4).map_err(ApiError::internal)?;
        if matches!(lot_status.as_str(), "VOIDED" | "DISPUTED") {
            return Err(ApiError::conflict("LOT_NOT_OPEN_TO_REVISIONS"));
        }

        if server_head != mutation.parent_hash {
            let conflict_id = Uuid::new_v4();
            sqlx::query(
                r#"insert into public.sync_conflicts
                   (id, lot_id, device_id, expected_parent_hash, server_head_hash, rejected_payload)
                   values ($1,$2,$3,$4,$5,$6)"#,
            )
            .bind(conflict_id)
            .bind(mutation.lot_id)
            .bind(request.device_id)
            .bind(&mutation.parent_hash)
            .bind(&server_head)
            .bind(&mutation.jcs_payload)
            .execute(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
            let conflict = json!({
                "code":"SYNC_CONFLICT",
                "lot_id":mutation.lot_id,
                "server_head_hash":server_head,
                "server_revision":server_revision,
                "conflict_id":conflict_id,
            });
            cache_idempotency(
                &mut tx,
                request.device_id,
                mutation.idempotency_key,
                409,
                &conflict,
                &request_hash,
            )
            .await?;
            append_audit(
                &mut tx,
                actor_id,
                auth.role,
                "SYNC_CONFLICT",
                Some(mutation.lot_id),
                Some(server_revision),
                "ANDROID_APK",
                &sha256_hex(&canonicalize(&mutation.jcs_payload).map_err(ApiError::internal)?),
                false,
            )
            .await?;
            enqueue_escalation(&mut tx, config, mutation.lot_id, "SYNC_CONFLICT").await?;
            conflicts.push(conflict);
            continue;
        }
        let new_revision = server_revision
            .checked_add(1)
            .ok_or_else(|| ApiError::unprocessable("REVISION_OVERFLOW"))?;
        let canonical = canonicalize(&mutation.jcs_payload).map_err(ApiError::internal)?;
        let new_hash = sha256_hex(&canonical);
        let sealed = seal_revision(
            config,
            mutation.lot_id,
            new_revision,
            org_id,
            &mutation.jcs_payload,
        )?;
        let evidence = sqlx::query(
            r#"select net_weight_t,cu_grade_pct,moisture_pct,irec_cert_id,scope2_tco2_per_t,
                      lab_pdf_sha256::text,energy_sig,lab_sig
               from public.lot_revisions where lot_id=$1 and rev_num=$2"#,
        )
        .bind(mutation.lot_id)
        .bind(server_revision)
        .fetch_optional(&mut *tx)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::conflict("LOT_REVISION_MISSING"))?;
        let net_weight = payload_string(&mutation.jcs_payload, "net_weight_t")
            .unwrap_or(evidence.try_get(0).map_err(ApiError::internal)?);
        if !super::is_canonical_decimal(&net_weight, false) {
            return Err(ApiError::unprocessable("INVALID_NET_WEIGHT"));
        }
        let energy_sig: Option<String> = evidence.try_get(6).map_err(ApiError::internal)?;
        let lab_sig: Option<String> = evidence.try_get(7).map_err(ApiError::internal)?;
        insert_revision(
            &mut tx,
            mutation.lot_id,
            new_revision,
            &mutation.parent_hash,
            &new_hash,
            &net_weight,
            evidence.try_get(1).map_err(ApiError::internal)?,
            evidence.try_get(2).map_err(ApiError::internal)?,
            evidence.try_get(3).map_err(ApiError::internal)?,
            evidence.try_get(4).map_err(ApiError::internal)?,
            evidence.try_get(5).map_err(ApiError::internal)?,
            &mutation.sig,
            energy_sig.as_deref(),
            lab_sig.as_deref(),
            Some(actor_id),
            Some(request.device_id),
            Some(&device_public_key),
            "QUEUED_FOR_ANCHOR",
            &sealed,
        )
        .await?;
        sqlx::query(
            "update public.lots set latest_revision=$2, curr_hash=$3, status='QUEUED_FOR_ANCHOR' where id=$1",
        )
        .bind(mutation.lot_id)
        .bind(new_revision)
        .bind(&new_hash)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        let result = json!({
            "lot_id":mutation.lot_id,
            "revision":new_revision,
            "curr_hash":new_hash,
            "idempotency_key":mutation.idempotency_key,
        });
        cache_idempotency(
            &mut tx,
            request.device_id,
            mutation.idempotency_key,
            200,
            &result,
            &request_hash,
        )
        .await?;
        append_audit(
            &mut tx,
            actor_id,
            auth.role,
            "SYNC_REVISION_ACCEPTED",
            Some(mutation.lot_id),
            Some(new_revision),
            "ANDROID_APK",
            &new_hash,
            true,
        )
        .await?;
        synced.push(result);
    }
    tx.commit().await.map_err(ApiError::internal)?;
    let has_conflicts = !conflicts.is_empty();
    Ok((
        json!({"synced":synced,"conflicts":conflicts}),
        has_conflicts,
    ))
}

async fn create_offline_genesis(
    config: &ApiConfig,
    auth: &AuthContext,
    device_id: Uuid,
    device_public_key: &str,
    tx: &mut Transaction<'_, Postgres>,
    mutation: &super::SyncMutation,
) -> Result<Value, ApiError> {
    if auth.role != UserRole::MineOperator || mutation.parent_hash != GENESIS_HASH {
        return Err(ApiError::not_found("LOT_NOT_FOUND"));
    }
    // Binding and device signature were already verified before the lot lookup.
    let lot_code = payload_string(&mutation.jcs_payload, "lot_code")
        .ok_or_else(|| ApiError::unprocessable("OFFLINE_LOT_CODE_REQUIRED"))?;
    let mv_license = payload_string(&mutation.jcs_payload, "mv_license")
        .filter(|value| value.starts_with("MV-"))
        .ok_or_else(|| ApiError::unprocessable("INVALID_MV_LICENSE"))?;
    let net_weight = payload_string(&mutation.jcs_payload, "net_weight_t")
        .filter(|value| super::is_canonical_decimal(value, false))
        .ok_or_else(|| ApiError::unprocessable("INVALID_NET_WEIGHT"))?;
    let concession = mutation
        .jcs_payload
        .get("concession_geojson")
        .cloned()
        .ok_or_else(|| ApiError::unprocessable("CONCESSION_GEOJSON_REQUIRED"))?;
    super::geojson::validate_concession(&concession).map_err(ApiError::unprocessable)?;
    let seal_uid = payload_string(&mutation.jcs_payload, "seal_uid_ntag424");
    let org_id = parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let canonical = canonicalize(&mutation.jcs_payload).map_err(ApiError::internal)?;
    let current_hash = sha256_hex(&canonical);
    let sealed = seal_revision(config, mutation.lot_id, 0, org_id, &mutation.jcs_payload)?;
    sqlx::query(
        r#"insert into public.lots
           (id,lot_code,org_id,mv_license,concession_geojson,seal_uid_ntag424,
            latest_revision,effective_revision,status,curr_hash,is_synthetic)
           values($1,$2,$3,$4,$5,$6,0,0,'QUEUED_FOR_ANCHOR',$7,false)"#,
    )
    .bind(mutation.lot_id)
    .bind(&lot_code)
    .bind(org_id)
    .bind(&mv_license)
    .bind(&concession)
    .bind(&seal_uid)
    .bind(&current_hash)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    insert_revision(
        tx,
        mutation.lot_id,
        0,
        GENESIS_HASH,
        &current_hash,
        &net_weight,
        None,
        None,
        None,
        None,
        None,
        &mutation.sig,
        None,
        None,
        Some(actor_id),
        Some(device_id),
        Some(device_public_key),
        "QUEUED_FOR_ANCHOR",
        &sealed,
    )
    .await?;
    let result = json!({
        "lot_id":mutation.lot_id,
        "revision":0,
        "curr_hash":current_hash,
        "idempotency_key":mutation.idempotency_key,
        "created_offline":true,
    });
    let request_hash =
        sha256_hex(&canonicalize(&mutation.jcs_payload).map_err(ApiError::internal)?);
    cache_idempotency(
        tx,
        device_id,
        mutation.idempotency_key,
        201,
        &result,
        &request_hash,
    )
    .await?;
    append_audit(
        tx,
        actor_id,
        auth.role,
        "LOT_CREATED_OFFLINE",
        Some(mutation.lot_id),
        Some(0),
        "ANDROID_APK",
        &current_hash,
        true,
    )
    .await?;
    Ok(result)
}

pub(crate) struct AssayEvidence {
    draft_id: Uuid,
    sample: String,
    report: String,
    replaces: Option<String>,
    copper: String,
    moisture: Option<String>,
}

impl AssayEvidence {
    pub(crate) fn from_fields(draft_id: Uuid, fields: &[Value]) -> Result<Self, ApiError> {
        fn field<'a>(fields: &'a [Value], key: &str) -> Result<Option<&'a str>, ApiError> {
            let mut entries = fields
                .iter()
                .filter(|f| f.get("key").and_then(Value::as_str) == Some(key));
            let first = entries.next();
            if entries.next().is_some() {
                return Err(ApiError::unprocessable("DUPLICATE_ASSAY_FIELD"));
            }
            match first.and_then(|f| f.get("value")) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(s)) => Ok(Some(s.trim()).filter(|s| !s.is_empty())),
                _ => Err(ApiError::unprocessable("INVALID_ASSAY_FIELD")),
            }
        }
        let required = |key| {
            field(fields, key)?.ok_or_else(|| ApiError::unprocessable("REQUIRED_ASSAY_FIELD"))
        };
        let identity = |value: &str| -> Result<String, ApiError> {
            let value = value.to_ascii_uppercase();
            if value.len() > 80
                || !value
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                || !value
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._/-".contains(&c))
            {
                return Err(ApiError::unprocessable("INVALID_ASSAY_ID"));
            }
            Ok(value)
        };
        let sample = identity(required("sample_id")?)?;
        let report = identity(required("report_id")?)?;
        let replaces = field(fields, "supersedes_report_id")?
            .map(identity)
            .transpose()?;
        if replaces.as_ref() == Some(&report) {
            return Err(ApiError::unprocessable("ASSAY_CANNOT_REPLACE_SELF"));
        }
        let copper = assay_percent(required("cu_grade_pct")?)?;
        let moisture = field(fields, "moisture_pct")?
            .map(assay_percent)
            .transpose()?;
        Ok(Self {
            draft_id,
            sample,
            report,
            replaces,
            copper,
            moisture,
        })
    }
}

fn assay_percent(value: &str) -> Result<String, ApiError> {
    let (whole, decimals) = value
        .split_once('.')
        .map_or((value, None), |(a, b)| (a, Some(b)));
    let number = whole.parse::<u8>().ok().filter(|n| *n <= 100);
    if number.is_none()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
        || decimals.is_some_and(|d| {
            !(1..=4).contains(&d.len())
                || !d.bytes().all(|b| b.is_ascii_digit())
                || (number == Some(100) && d.bytes().any(|b| b != b'0'))
        })
    {
        return Err(ApiError::unprocessable("INVALID_ASSAY_PERCENT"));
    }
    Ok(value.to_owned())
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn append_domain_revision(
    pool: &PgPool,
    config: &ApiConfig,
    auth: &AuthContext,
    lot_id: Uuid,
    payload: &Value,
    signature: &str,
    signature_kind: &str,
    event_type: &str,
    source: &str,
    assay: Option<&AssayEvidence>,
) -> Result<Value, ApiError> {
    verify_actor_signature(pool, auth, payload, signature).await?;
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let lot = sqlx::query("select org_id,latest_revision,curr_hash::text as curr_hash, status::text as lot_status from public.lots where id=$1 for update")
        .bind(lot_id).fetch_optional(&mut *tx).await.map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    let previous_revision: i32 = lot.try_get("latest_revision").map_err(ApiError::internal)?;
    let row = sqlx::query(
        r#"select net_weight_t,cu_grade_pct,moisture_pct,irec_cert_id,scope2_tco2_per_t,
                  lab_pdf_sha256::text as lab_pdf_sha256,mine_sig,energy_sig,lab_sig
           from public.lot_revisions where lot_id=$1 and rev_num=$2"#,
    )
    .bind(lot_id)
    .bind(previous_revision)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::conflict("LOT_REVISION_MISSING"))?;
    let lot_status: String = lot.try_get("lot_status").map_err(ApiError::internal)?;
    if matches!(lot_status.as_str(), "VOIDED" | "DISPUTED") {
        return Err(ApiError::conflict("LOT_NOT_OPEN_TO_REVISIONS"));
    }
    let (evidence_milestone, custody_acceptance_seq) = if let Some(evidence) = assay {
        // Serialize against reassignment and keep consuming the draft, adding
        // the revision, report linkage, and the audit event atomic.
        let milestone = sqlx::query_scalar::<_, Uuid>(
            r#"select m.id from public.contract_milestones m join public.lot_contracts c on c.id=m.contract_id
               where m.lot_id=$1 and m.milestone_code='ASSAY_SIGNED'
                 and m.assigned_user_id=$2 and c.status='ACTIVE' for update of m,c"#,
        )
        .bind(lot_id).bind(actor_id).fetch_optional(&mut *tx).await.map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::forbidden("MILESTONE_NOT_ASSIGNED"))?;
        let accepted =
            super::custody::assert_received_for_assay(&mut tx, lot_id, &evidence.sample, actor_id)
                .await?;
        let prior = sqlx::query_as::<_, (String, String)>(
            "select sample_code,report_no from public.lot_assay_reports where lot_id=$1 order by rev_num desc limit 1",
        )
        .bind(lot_id).fetch_optional(&mut *tx).await.map_err(ApiError::internal)?;
        if let Some((sample, report)) = prior {
            if sample != evidence.sample || evidence.replaces.as_ref() != Some(&report) {
                return Err(ApiError::conflict(
                    "ASSAY_REPLACEMENT_DOES_NOT_MATCH_LATEST_REPORT",
                ));
            }
        } else if evidence.replaces.is_some() {
            return Err(ApiError::conflict("ASSAY_PREVIOUS_REPORT_NOT_REGISTERED"));
        }
        let already: bool = sqlx::query_scalar(
            "select exists(select 1 from public.lot_assay_reports where lot_id=$1 and report_no=$2)",
        ).bind(lot_id).bind(&evidence.report).fetch_one(&mut *tx).await.map_err(ApiError::internal)?;
        if already {
            return Err(ApiError::conflict("ASSAY_REPORT_ALREADY_REGISTERED"));
        }
        let reused_pdf: bool = sqlx::query_scalar(
            r#"select exists(select 1 from public.lot_assay_reports ar
               join public.lot_revisions r on r.lot_id=ar.lot_id and r.rev_num=ar.rev_num
               where ar.lot_id=$1 and r.lab_pdf_sha256=$2)"#,
        )
        .bind(lot_id)
        .bind(payload_string(payload, "lab_pdf_sha256"))
        .fetch_one(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        if reused_pdf {
            return Err(ApiError::conflict("ASSAY_PDF_ALREADY_REGISTERED"));
        }
        let changed = sqlx::query(
            r#"update public.assay_drafts
               set consumed_at=now(),approved_json_sha256=$5,extracted_fields=$6,box_2d=$7
               where id=$1 and lot_id=$2 and created_by=$3 and consumed_at is null and pdf_sha256=$4"#,
        )
        .bind(evidence.draft_id).bind(lot_id).bind(actor_id)
        .bind(payload_string(payload,"lab_pdf_sha256"))
        .bind(payload_string(payload,"approved_json_sha256"))
        .bind(&payload["extracted_fields"]).bind(&payload["box_2d"])
        .execute(&mut *tx).await.map_err(ApiError::internal)?;
        if changed.rows_affected() != 1 {
            return Err(ApiError::conflict("ASSAY_DRAFT_MISSING_OR_CONSUMED"));
        }
        (Some(milestone), Some(accepted))
    } else {
        (None, None)
    };
    let org_id: Uuid = lot.try_get("org_id").map_err(ApiError::internal)?;
    let previous_hash: String = lot.try_get("curr_hash").map_err(ApiError::internal)?;
    let new_revision = previous_revision
        .checked_add(1)
        .ok_or_else(|| ApiError::unprocessable("REVISION_OVERFLOW"))?;
    let new_hash = sha256_hex(&canonicalize(payload).map_err(ApiError::internal)?);
    let sealed = seal_revision(config, lot_id, new_revision, org_id, payload)?;

    let current_energy: Option<String> = row.try_get("energy_sig").map_err(ApiError::internal)?;
    let current_lab: Option<String> = row.try_get("lab_sig").map_err(ApiError::internal)?;
    let energy_sig = if signature_kind == "energy" {
        Some(signature)
    } else {
        current_energy.as_deref()
    };
    let lab_sig = if signature_kind == "lab" {
        Some(signature)
    } else {
        current_lab.as_deref()
    };
    let mine_sig: String = row.try_get("mine_sig").map_err(ApiError::internal)?;
    let net_weight = payload_string(payload, "net_weight_t").unwrap_or(
        row.try_get::<String, _>("net_weight_t")
            .map_err(ApiError::internal)?,
    );
    insert_revision(
        &mut tx,
        lot_id,
        new_revision,
        &previous_hash,
        &new_hash,
        &net_weight,
        assay
            .map(|e| e.copper.clone())
            .or(payload_string(payload, "cu_grade_pct"))
            .or(row.try_get("cu_grade_pct").map_err(ApiError::internal)?),
        if let Some(evidence) = assay {
            evidence.moisture.clone()
        } else {
            payload_string(payload, "moisture_pct")
                .or(row.try_get("moisture_pct").map_err(ApiError::internal)?)
        },
        payload_string(payload, "irec_cert_id")
            .or(row.try_get("irec_cert_id").map_err(ApiError::internal)?),
        payload_string(payload, "scope2_tco2_per_t").or(row
            .try_get("scope2_tco2_per_t")
            .map_err(ApiError::internal)?),
        payload_string(payload, "lab_pdf_sha256")
            .or(row.try_get("lab_pdf_sha256").map_err(ApiError::internal)?),
        &mine_sig,
        energy_sig,
        lab_sig,
        None,
        None,
        None,
        "QUEUED_FOR_ANCHOR",
        &sealed,
    )
    .await?;
    if let Some(evidence) = assay {
        sqlx::query(
            r#"insert into public.lot_assay_reports
               (lot_id,rev_num,sample_code,report_no,supersedes_report_no,custody_acceptance_seq)
               values($1,$2,$3,$4,$5,$6)"#,
        )
        .bind(lot_id)
        .bind(new_revision)
        .bind(&evidence.sample)
        .bind(&evidence.report)
        .bind(&evidence.replaces)
        .bind(custody_acceptance_seq)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    }
    sqlx::query(
        "update public.lots set latest_revision=$2,curr_hash=$3,status='QUEUED_FOR_ANCHOR' where id=$1",
    )
    .bind(lot_id)
    .bind(new_revision)
    .bind(&new_hash)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    if let Some(milestone_code) = match event_type {
        "IREC_ATTACHED" => Some("IREC_ATTACHED"),
        "ASSAY_SIGNED" => Some("ASSAY_SIGNED"),
        _ => None,
    } {
        sqlx::query(
            r#"update public.contract_milestones
               set status='COMPLETED',completed_at_utc=now(),evidence_sig_hash=$3
               where lot_id=$1 and milestone_code=$2 and status<>'COMPLETED'
                 and ($4::uuid is null or id=$4)"#,
        )
        .bind(lot_id)
        .bind(milestone_code)
        .bind(sha256_hex(signature.as_bytes()))
        .bind(evidence_milestone)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    }
    if event_type == "ASSAY_SIGNED" {
        enqueue_escalation(&mut tx, config, lot_id, "ASSAY_SIGNED").await?;
    }
    append_audit(
        &mut tx,
        actor_id,
        auth.role,
        event_type,
        Some(lot_id),
        Some(new_revision),
        source,
        &new_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(
        json!({"rev":new_revision,"curr_hash":new_hash,"state":"QUEUED_FOR_ANCHOR",
        "report_no":assay.map(|a| &a.report),"sample_code":assay.map(|a| &a.sample)}),
    )
}

pub(crate) async fn audit_logs(pool: &PgPool) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        r#"
        select chain_id, seq, created_at, actor_id::text as actor_id, role, event_type,
               lot_id, rev_num, source_client, prev_hash::text as prev_hash,
               curr_hash::text as curr_hash, payload_jcs_sha256::text as payload_jcs_sha256,
               sig_valid,
               encode(digest(prev_hash || seq::text || created_at::text || coalesce(actor_id::text, '') || event_type || payload_jcs_sha256, 'sha256'), 'hex') = curr_hash as computed_ok
        from public.audit_logs order by chain_id, seq
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?;
    let mut items = Vec::with_capacity(rows.len());
    let mut chain_valid = true;
    let mut previous_by_chain = std::collections::HashMap::<String, String>::new();
    for row in rows {
        let chain_id: String = row.try_get("chain_id").map_err(ApiError::internal)?;
        let prev_hash: String = row.try_get("prev_hash").map_err(ApiError::internal)?;
        let expected_prev = previous_by_chain
            .get(&chain_id)
            .map(String::as_str)
            .unwrap_or(GENESIS_HASH);
        let computed_ok: bool = row.try_get("computed_ok").map_err(ApiError::internal)?;
        let link_ok = prev_hash == expected_prev;
        if !link_ok || !computed_ok {
            chain_valid = false;
        }
        let curr_hash: String = row.try_get("curr_hash").map_err(ApiError::internal)?;
        previous_by_chain.insert(chain_id.clone(), curr_hash.clone());
        items.push(json!({
            "chainId":chain_id,
            "seq":row.try_get::<i64,_>("seq").map_err(ApiError::internal)?,
            "createdAt":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
            "actorId":row.try_get::<Option<String>,_>("actor_id").map_err(ApiError::internal)?,
            "role":row.try_get::<String,_>("role").map_err(ApiError::internal)?,
            "eventType":row.try_get::<String,_>("event_type").map_err(ApiError::internal)?,
            "lotId":row.try_get::<Option<Uuid>,_>("lot_id").map_err(ApiError::internal)?,
            "revNum":row.try_get::<Option<i32>,_>("rev_num").map_err(ApiError::internal)?,
            "sourceClient":row.try_get::<String,_>("source_client").map_err(ApiError::internal)?,
            "prevHash":prev_hash,
            "currHash":curr_hash,
            "payloadJcsSha256":row.try_get::<String,_>("payload_jcs_sha256").map_err(ApiError::internal)?,
            "sigValid":row.try_get::<bool,_>("sig_valid").map_err(ApiError::internal)?,
            "chainStatus":if computed_ok && link_ok {"LINKED"} else {"BROKEN_CHAIN"},
        }));
    }
    Ok(json!({"items":items,"chain_valid":chain_valid}))
}

#[allow(clippy::too_many_arguments)]
async fn insert_revision(
    tx: &mut Transaction<'_, Postgres>,
    lot_id: Uuid,
    rev_num: i32,
    prev_hash: &str,
    jcs_hash: &str,
    net_weight: &str,
    cu_grade: Option<String>,
    moisture: Option<String>,
    irec: Option<String>,
    scope2: Option<String>,
    lab_pdf_hash: Option<String>,
    mine_sig: &str,
    energy_sig: Option<&str>,
    lab_sig: Option<&str>,
    signer_user_id: Option<Uuid>,
    signer_device_id: Option<Uuid>,
    signer_pubkey_ed25519: Option<&str>,
    state: &str,
    sealed: &SealedRevision,
) -> Result<(), ApiError> {
    sqlx::query(
        r#"
        insert into public.lot_revisions
          (id,lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,cu_grade_pct,moisture_pct,
           irec_cert_id,scope2_tco2_per_t,lab_pdf_sha256,wrapped_dek,kek_version,nonce_12b,
           ciphertext_uri,mine_sig,energy_sig,lab_sig,signer_user_id,signer_device_id,
           signer_pubkey_ed25519,state)
        values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,1,$13,$14,$15,$16,$17,$18,$19,$20,cast($21 as public.revision_state))
        "#,
    )
    .bind(sealed.revision_id)
    .bind(lot_id)
    .bind(rev_num)
    .bind(prev_hash)
    .bind(jcs_hash)
    .bind(net_weight)
    .bind(cu_grade)
    .bind(moisture)
    .bind(irec)
    .bind(scope2)
    .bind(lab_pdf_hash)
    .bind(&sealed.wrapped_dek)
    .bind(&sealed.payload_nonce)
    .bind(&sealed.ciphertext_uri)
    .bind(mine_sig)
    .bind(energy_sig)
    .bind(lab_sig)
    .bind(signer_user_id)
    .bind(signer_device_id)
    .bind(signer_pubkey_ed25519)
    .bind(state)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    sqlx::query(
        "insert into public.revision_payloads (revision_id,aad_jcs,ciphertext) values ($1,$2,$3)",
    )
    .bind(sealed.revision_id)
    .bind(&sealed.aad)
    .bind(&sealed.ciphertext)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

fn seal_revision(
    config: &ApiConfig,
    lot_id: Uuid,
    rev_num: i32,
    org_id: Uuid,
    payload: &Value,
) -> Result<SealedRevision, ApiError> {
    let kek = config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let mut dek = [0u8; 32];
    rand::rngs::OsRng
        .try_fill_bytes(&mut dek)
        .map_err(ApiError::internal)?;
    let aad = json!({"lot_id":lot_id,"rev":rev_num,"org_did":org_id});
    let plaintext = canonicalize(payload).map_err(ApiError::internal)?;
    let encrypted = encrypt_aes256_gcm(&plaintext, &dek, &aad).map_err(ApiError::internal)?;
    let wrapped = encrypt_aes256_gcm(&dek, kek, &aad).map_err(ApiError::internal)?;
    let mut wrapped_dek = Vec::with_capacity(wrapped.nonce.len() + wrapped.ciphertext.len());
    wrapped_dek.extend_from_slice(&wrapped.nonce);
    wrapped_dek.extend_from_slice(&wrapped.ciphertext);
    let revision_id = Uuid::new_v4();
    Ok(SealedRevision {
        revision_id,
        wrapped_dek,
        payload_nonce: encrypted.nonce.to_vec(),
        ciphertext: encrypted.ciphertext,
        aad,
        ciphertext_uri: format!("db://revision-payload/{revision_id}"),
    })
}

async fn cached_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    device_id: Uuid,
    key: Uuid,
    request_hash: &str,
) -> Result<Option<Value>, ApiError> {
    let row = sqlx::query(
        "select response_json,request_sha256::text from public.sync_idempotency where device_id=$1 and idempotency_key=$2",
    )
    .bind(device_id)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let stored_hash: String = row.try_get("request_sha256").map_err(ApiError::internal)?;
    if stored_hash != request_hash {
        return Err(ApiError::conflict("IDEMPOTENCY_PAYLOAD_MISMATCH"));
    }
    row.try_get("response_json")
        .map(Some)
        .map_err(ApiError::internal)
}

async fn cache_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    device_id: Uuid,
    key: Uuid,
    status: i32,
    response: &Value,
    request_hash: &str,
) -> Result<(), ApiError> {
    sqlx::query(
        r#"insert into public.sync_idempotency
           (device_id,idempotency_key,status_code,response_json,request_sha256)
           values ($1,$2,$3,$4,$5) on conflict (device_id,idempotency_key) do nothing"#,
    )
    .bind(device_id)
    .bind(key)
    .bind(status)
    .bind(response)
    .bind(request_hash)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

async fn assert_registered_device(
    pool: &PgPool,
    auth: &AuthContext,
    device_id: Uuid,
) -> Result<String, ApiError> {
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let public_key: Option<String> = sqlx::query_scalar(
        r#"select pubkey_ed25519 from public.user_device_keys
           where user_id=$1 and device_id=$2 and revoked_at is null"#,
    )
    .bind(actor_id)
    .bind(device_id)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?;
    public_key.ok_or_else(|| ApiError::unauthorized("DEVICE_KEY_NOT_REGISTERED"))
}

fn validate_sync_binding(device_id: Uuid, mutation: &super::SyncMutation) -> Result<(), ApiError> {
    for key in [
        "lab_pdf_sha256",
        "cu_grade_pct",
        "moisture_pct",
        "irec_cert_id",
        "scope2_tco2_per_t",
        "report_id",
        "sample_id",
        "supersedes_report_id",
    ] {
        if mutation.jcs_payload.get(key).is_some() {
            return Err(ApiError::unprocessable("SYNC_CANNOT_SET_SIGNED_EVIDENCE"));
        }
    }
    let binding = mutation
        .jcs_payload
        .get("_sync")
        .and_then(Value::as_object)
        .ok_or_else(|| ApiError::unprocessable("SYNC_BINDING_REQUIRED"))?;
    let device_id = device_id.to_string();
    let idempotency_key = mutation.idempotency_key.to_string();
    let lot_id = mutation.lot_id.to_string();
    let matches = binding.get("device_id").and_then(Value::as_str) == Some(device_id.as_str())
        && binding.get("idempotency_key").and_then(Value::as_str) == Some(idempotency_key.as_str())
        && binding.get("lot_id").and_then(Value::as_str) == Some(lot_id.as_str())
        && binding.get("parent_hash").and_then(Value::as_str)
            == Some(mutation.parent_hash.as_str());
    if !matches {
        return Err(ApiError::unprocessable("SYNC_BINDING_MISMATCH"));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn append_audit(
    tx: &mut Transaction<'_, Postgres>,
    actor_id: Uuid,
    role: UserRole,
    event_type: &str,
    lot_id: Option<Uuid>,
    rev_num: Option<i32>,
    source: &str,
    payload_hash: &str,
    sig_valid: bool,
) -> Result<(), ApiError> {
    let role = serde_json::to_value(role)
        .map_err(ApiError::internal)?
        .as_str()
        .unwrap_or("UNKNOWN")
        .to_owned();
    sqlx::query("select public.append_audit_log($1,$2,$3,$4,$5,$6,$7,$8::char(64),$9)")
        .bind("global")
        .bind(actor_id)
        .bind(role)
        .bind(event_type)
        .bind(lot_id)
        .bind(rev_num)
        .bind(source)
        .bind(payload_hash)
        .bind(sig_valid)
        .execute(&mut **tx)
        .await
        .map_err(ApiError::internal)?;
    Ok(())
}

pub(crate) async fn enqueue_escalation(
    tx: &mut Transaction<'_, Postgres>,
    config: &ApiConfig,
    lot_id: Uuid,
    event_type: &str,
) -> Result<(), ApiError> {
    let plan = escalation_plan(event_type)
        .map_err(|_| ApiError::internal("unsupported escalation event"))?;
    let row = sqlx::query("select lot_code,latest_revision from public.lots where id=$1")
        .bind(lot_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(ApiError::internal)?;
    let lot_code: String = row.try_get("lot_code").map_err(ApiError::internal)?;
    let revision: i32 = row.try_get("latest_revision").map_err(ApiError::internal)?;
    let body = format!("MineraProof: {event_type} · {lot_code}");
    let payload_hash = sha256_hex(
        &canonicalize(&json!({
            "event_type":event_type,
            "lot_id":lot_id,
            "lot_code":lot_code,
            "revision":revision,
        }))
        .map_err(ApiError::internal)?,
    );

    if plan.channels.contains(&AlertChannel::InApp) {
        let key = config
            .kms_kek
            .as_ref()
            .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
        let aad = json!({"lot_id":lot_id,"revision":revision,"kind":"SYSTEM_EVENT"});
        let envelope =
            encrypt_aes256_gcm(body.as_bytes(), key, &aad).map_err(ApiError::internal)?;
        let mut encrypted = envelope.nonce.to_vec();
        encrypted.extend_from_slice(&envelope.ciphertext);
        sqlx::query(
            r#"insert into public.lot_messages
               (lot_id,rev_num,sender_user_id,sender_role,message_type,body_enc,body_sha256)
               values($1,$2,null,'SYSTEM','SYSTEM_EVENT',$3,$4)"#,
        )
        .bind(lot_id)
        .bind(revision)
        .bind(encrypted)
        .bind(sha256_hex(body.as_bytes()))
        .execute(&mut **tx)
        .await
        .map_err(ApiError::internal)?;
    }

    let recipients = sqlx::query(
        r#"select distinct u.email,u.phone_e164,r.role::text as role
           from public.users u
           join public.user_roles r on r.user_id=u.id
           join public.lots l on l.id=$1
           left join public.lot_contracts c on c.lot_id=l.id
           where u.is_active and r.role::text = any($2::text[])
             and (
               r.role='SECURITY_ADMIN'
               or (r.role='MINE_OPERATOR' and u.org_id=l.org_id)
               or (r.role='CUSTOMS_BUYER' and u.org_id=c.buyer_org_id)
               or (r.role in ('ENERGY_PROVIDER','LAB_AUDITOR','DRIVER') and exists(
                    select 1 from public.contract_milestones m
                    where m.lot_id=l.id and m.assigned_role=r.role
                      and m.assigned_user_id=u.id
               ))
             )"#,
    )
    .bind(lot_id)
    .bind(&plan.recipient_roles)
    .fetch_all(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    for channel in plan.channels {
        let (channel_name, use_email) = match channel {
            AlertChannel::InApp => continue,
            AlertChannel::ResendEmail => ("RESEND_EMAIL", true),
            AlertChannel::SendSmsMn => ("SENDSMS_MN", false),
        };
        for recipient in &recipients {
            let target: Option<String> = if use_email {
                recipient.try_get("email").map_err(ApiError::internal)?
            } else {
                recipient
                    .try_get("phone_e164")
                    .map_err(ApiError::internal)?
            };
            let Some(target) = target else { continue };
            sqlx::query(
                r#"insert into public.notification_outbox
                   (lot_id,event_type,channel,recipient,subject,body,payload_sha256)
                   values($1,$2,$3,$4,$5,$6,$7)
                   on conflict (lot_id,event_type,channel,recipient,payload_sha256) do nothing"#,
            )
            .bind(lot_id)
            .bind(event_type)
            .bind(channel_name)
            .bind(target)
            .bind(format!("MineraProof {event_type}: {lot_code}"))
            .bind(&body)
            .bind(&payload_hash)
            .execute(&mut **tx)
            .await
            .map_err(ApiError::internal)?;
        }
    }
    Ok(())
}

pub(crate) fn parse_uuid(value: &str, code: &'static str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(value).map_err(|_| ApiError::unauthorized(code))
}

pub(crate) async fn verify_actor_signature(
    pool: &PgPool,
    auth: &AuthContext,
    payload: &Value,
    signature: &str,
) -> Result<(), ApiError> {
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let key: Option<String> = sqlx::query_scalar(
        r#"select coalesce(u.device_pubkey_ed25519,o.active_pubkey_ed25519)
           from public.users u left join public.organizations o on o.id=u.org_id
           where u.id=$1 and u.is_active"#,
    )
    .bind(actor_id)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    .flatten();
    let public_key = decode_fixed::<32>(
        key.as_deref()
            .ok_or_else(|| ApiError::unauthorized("SIGNING_KEY_NOT_REGISTERED"))?,
    )?;
    let signature = decode_fixed::<64>(signature)?;
    verify_passport_signature(payload, &public_key, &signature)
        .map_err(|_| ApiError::unprocessable("INVALID_SIGNATURE"))
}

pub(crate) async fn verify_device_signature(
    pool: &PgPool,
    auth: &AuthContext,
    device_id: Uuid,
    payload: &Value,
    signature: &str,
) -> Result<(), ApiError> {
    let actor_id = parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let key: Option<String> = sqlx::query_scalar(
        r#"select pubkey_ed25519 from public.user_device_keys
           where user_id=$1 and device_id=$2 and revoked_at is null"#,
    )
    .bind(actor_id)
    .bind(device_id)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?;
    let key = key.ok_or_else(|| ApiError::unauthorized("DEVICE_KEY_NOT_REGISTERED"))?;
    verify_with_public_key(&key, payload, signature)?;
    sqlx::query(
        "update public.user_device_keys set last_seen_at=now() where user_id=$1 and device_id=$2",
    )
    .bind(actor_id)
    .bind(device_id)
    .execute(pool)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

pub(crate) fn verify_with_public_key(
    public_key: &str,
    payload: &Value,
    signature: &str,
) -> Result<(), ApiError> {
    let public_key = decode_fixed::<32>(public_key)?;
    let signature = decode_fixed::<64>(signature)?;
    verify_passport_signature(payload, &public_key, &signature)
        .map_err(|_| ApiError::unprocessable("INVALID_SIGNATURE"))
}

pub(crate) fn validate_public_key(public_key: &str) -> Result<(), ApiError> {
    let _ = decode_fixed::<32>(public_key)?;
    Ok(())
}

fn decode_fixed<const N: usize>(value: &str) -> Result<[u8; N], ApiError> {
    let bytes = hex::decode(value)
        .or_else(|_| STANDARD.decode(value))
        .or_else(|_| URL_SAFE_NO_PAD.decode(value))
        .map_err(|_| ApiError::unprocessable("INVALID_CRYPTO_ENCODING"))?;
    bytes
        .try_into()
        .map_err(|_| ApiError::unprocessable("INVALID_CRYPTO_LENGTH"))
}

fn payload_string(payload: &Value, key: &str) -> Option<String> {
    payload.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn i64_to_u64(value: i32) -> Result<u64, ApiError> {
    u64::try_from(value).map_err(ApiError::internal)
}

fn i64_to_u32(value: i64) -> Result<u32, ApiError> {
    u32::try_from(value).map_err(ApiError::internal)
}

#[allow(dead_code)]
fn encode_blob(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}
