use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use mineraproof_api_gateway::{ApiConfig, AppState, app};
use mineraproof_trust_core::{canonicalize, sha256_hex};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;

async fn receipt(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
#[ignore = "requires MINERAPROOF_GPS_TEST_DATABASE_URL (disposable PostgreSQL)"]
async fn weighbridge_pins_exact_lot_and_replays_an_immutable_receipt() {
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&std::env::var("MINERAPROOF_GPS_TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let database: String = sqlx::query_scalar("select current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(database, "mineraproof_gps_test", "refusing a non-test DB");
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .unwrap();

    let org = Uuid::new_v4();
    let other_org = Uuid::new_v4();
    let actor = Uuid::new_v4();
    let disabled = Uuid::new_v4();
    let old_lot = Uuid::new_v4();
    let newer_lot = Uuid::new_v4();
    let other_lot = Uuid::new_v4();
    let license = "MV-818181";
    for id in [org, other_org] {
        sqlx::query("insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519) values($1,$2,'Synthetic','MINE',$3)")
            .bind(id).bind(format!("did:web:weighbridge.invalid:{id}")).bind("0".repeat(64))
            .execute(&pool).await.unwrap();
    }
    for (id, active) in [(actor, true), (disabled, false)] {
        sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name,is_active) values($1,$2,$3,'unused','Synthetic operator',$4)")
            .bind(id).bind(org).bind(format!("{id}@weighbridge.invalid")).bind(active)
            .execute(&pool).await.unwrap();
        sqlx::query("insert into public.user_roles(user_id,role) values($1,'MINE_OPERATOR')")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    for (id, owner, code, days_ago) in [
        (old_lot, org, "MN-CU-2026-8811", 2),
        (newer_lot, org, "MN-CU-2026-8812", 1),
        (other_lot, other_org, "MN-CU-2026-8813", 0),
    ] {
        sqlx::query(
            r#"insert into public.lots
                 (id,org_id,lot_code,mv_license,concession_geojson,curr_hash,created_at,is_synthetic)
               values($1,$2,$3,$4,$5,$6,now()-($7::integer*interval '1 day'),true)"#,
        )
        .bind(id).bind(owner).bind(code).bind(license)
        .bind(json!({"type":"Polygon","coordinates":[]})).bind("0".repeat(64))
        .bind(days_ago).execute(&pool).await.unwrap();
    }
    let router = app(AppState::with_postgres(ApiConfig::default(), pool.clone()));
    let token = format!("Bearer demo:MINE_OPERATOR:{actor}:{org}");
    let disabled_token = format!("Bearer demo:MINE_OPERATOR:{disabled}:{org}");
    let call = |auth: &str, body: &Value| {
        router.clone().oneshot(
            Request::post("/api/v1/tools/weighbridge/import")
                .header("authorization", auth)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
    };
    let row = |ticket: &str| {
        json!({"ticket_no":ticket,"truck_plate":"1234УБА",
            "gross_kg":"21000","tare_kg":"1000","net_kg":"20000",
            "weighed_at_utc":"2026-07-01T03:00:00Z","mv_license":license})
    };
    let batch = Uuid::new_v4();
    let input = json!({"batch_id":batch,"lot_id":old_lot,"rows":[row("T-8811")]});
    let missing_lot = json!({"batch_id":batch,"rows":[row("T-8811")]});
    assert_eq!(
        call(&token, &missing_lot).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let foreign = json!({"batch_id":batch,"lot_id":other_lot,"rows":[row("T-8811")]});
    let denied = receipt(call(&token, &foreign).await.unwrap()).await;
    assert_eq!(denied.0, StatusCode::FORBIDDEN);
    assert_eq!(denied.1["code"], "LOT_NOT_OWNED");
    let inactive = receipt(call(&disabled_token, &input).await.unwrap()).await;
    assert_eq!(inactive.0, StatusCode::FORBIDDEN);
    assert_eq!(inactive.1["code"], "ACTIVE_MINE_OPERATOR_REQUIRED");
    let mut other_license = row("T-8811");
    other_license["mv_license"] = json!("MV-181818");
    let wrong_license = json!({"batch_id":batch,"lot_id":old_lot,"rows":[other_license]});
    let denied = receipt(call(&token, &wrong_license).await.unwrap()).await;
    assert_eq!(denied.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(denied.1["code"], "WEIGHBRIDGE_LICENSE_MISMATCH");

    let (left, right) = tokio::join!(call(&token, &input), call(&token, &input));
    let (one, two) = (receipt(left.unwrap()).await, receipt(right.unwrap()).await);
    assert!(
        (one.0, two.0) == (StatusCode::CREATED, StatusCode::OK)
            || (one.0, two.0) == (StatusCode::OK, StatusCode::CREATED),
        "{one:?} {two:?}"
    );
    assert_eq!(one.1, two.1);
    assert_eq!(one.1["batch_id"], json!(batch));
    assert_eq!(one.1["lot_id"], json!(old_lot));
    assert_eq!(one.1["imported"], 1);
    assert_eq!(one.1["duplicates"], 0);
    let source_hash =
        sha256_hex(&canonicalize(&json!({"lot_id":old_lot,"row":row("T-8811")})).unwrap());
    let binding = sqlx::query_as::<_,(Uuid,String)>(
        "select lot_id,source_jcs_sha256::text from public.weighbridge_events where org_id=$1 and ticket_no='T-8811'",
    ).bind(org).fetch_one(&pool).await.unwrap();
    assert_eq!(binding, (old_lot, source_hash));
    let audit_count:i64=sqlx::query_scalar(
        "select count(*) from public.audit_logs where lot_id=$1 and event_type='WEIGHBRIDGE_BATCH_IMPORTED'",
    ).bind(old_lot).fetch_one(&pool).await.unwrap();
    assert_eq!(audit_count, 1);

    let changed = json!({"batch_id":batch,"lot_id":newer_lot,"rows":[row("T-8811")]});
    let denied = receipt(call(&token, &changed).await.unwrap()).await;
    assert_eq!(denied.0, StatusCode::CONFLICT);
    assert_eq!(denied.1["code"], "IDEMPOTENCY_PAYLOAD_MISMATCH");

    let mut rewritten = row("T-8811");
    rewritten["truck_plate"] = json!("2211УБА");
    let changed_body = json!({"batch_id":batch,"lot_id":old_lot,"rows":[rewritten]});
    assert_eq!(
        call(&token, &changed_body).await.unwrap().status(),
        StatusCode::CONFLICT
    );

    let different_batch = Uuid::new_v4();
    let formerly_used_ticket = json!({"batch_id":different_batch,"lot_id":newer_lot,"rows":[row("A-rollback"),row("T-8811")]});
    assert_eq!(
        call(&token, &formerly_used_ticket).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    let wrongly_inserted: i64 = sqlx::query_scalar(
        "select count(*) from public.weighbridge_events where org_id=$1 and lot_id=$2",
    )
    .bind(org)
    .bind(newer_lot)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(wrongly_inserted, 0);

    let duplicates = json!({"batch_id":different_batch,"lot_id":old_lot,"rows":[row("T-8811")]});
    let duplicate = receipt(call(&token, &duplicates).await.unwrap()).await;
    assert_eq!(duplicate.0, StatusCode::CREATED);
    assert_eq!(duplicate.1["imported"], 0);
    assert_eq!(duplicate.1["duplicates"], 1);

    let legacy_row = row("T-LEGACY");
    let legacy_hash = sha256_hex(&canonicalize(&legacy_row).unwrap());
    sqlx::query(
        r#"insert into public.weighbridge_events
              (batch_id,lot_id,org_id,submitted_by,ticket_no,truck_plate,gross_kg,tare_kg,
               net_kg,weighed_at_utc,mv_license,source_jcs_sha256)
           values($1,$2,$3,$4,'T-LEGACY','1234УБА','21000','1000','20000',
                  '2026-07-01T03:00:00Z'::timestamptz,$5,$6)"#,
    )
    .bind(Uuid::new_v4())
    .bind(old_lot)
    .bind(org)
    .bind(actor)
    .bind(license)
    .bind(&legacy_hash)
    .execute(&pool)
    .await
    .unwrap();
    let legacy_attempt = json!({"batch_id":Uuid::new_v4(),"lot_id":old_lot,"rows":[legacy_row]});
    let legacy_receipt = receipt(call(&token, &legacy_attempt).await.unwrap()).await;
    assert_eq!(legacy_receipt.0, StatusCode::CREATED);
    assert_eq!(legacy_receipt.1["duplicates"], 1);
    let legacy_stored = sqlx::query_scalar::<_, String>(
        "select source_jcs_sha256::text from public.weighbridge_events where org_id=$1 and ticket_no='T-LEGACY'",
    ).bind(org).fetch_one(&pool).await.unwrap();
    assert_eq!(legacy_stored, legacy_hash);

    let direct_change = sqlx::query(
        "update public.weighbridge_import_batches set imported=0 where submitted_by=$1 and batch_id=$2",
    ).bind(actor).bind(batch).execute(&pool).await;
    assert!(direct_change.is_err());
}
