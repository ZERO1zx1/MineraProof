use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use mineraproof_api_gateway::{ApiConfig, AppState, app};
use mineraproof_trust_core::passport_signing_message;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use std::process::Command;
use tower::ServiceExt;
use uuid::Uuid;

fn sign(value: &Value) -> String {
    let dir = std::env::temp_dir().join(format!("mineraproof-gps-{}", Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let key = dir.join("fixture.der");
    let message = dir.join("payload");
    std::fs::write(
        &key,
        hex::decode(concat!(
            "302e020100300506032b657004220420",
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"
        ))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(&message, passport_signing_message(value).unwrap()).unwrap();
    let result = Command::new("openssl")
        .args(["pkeyutl", "-sign", "-rawin", "-keyform", "DER", "-inkey"])
        .arg(&key)
        .arg("-in")
        .arg(&message)
        .output()
        .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(result.status.success());
    hex::encode(result.stdout)
}

// Uses a disposable PostgreSQL database and a public RFC 8032 test seed,
// never the deployment database or a real Android signing key.
#[tokio::test]
#[ignore = "requires MINERAPROOF_GPS_TEST_DATABASE_URL (empty disposable DB) and OpenSSL"]
async fn gps_retry_privacy_and_outage_window() {
    let url = std::env::var("MINERAPROOF_GPS_TEST_DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    let database: String = sqlx::query_scalar("select current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        database, "mineraproof_gps_test",
        "refusing a non-test database"
    );
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .unwrap();
    let org = Uuid::new_v4();
    let other_org = Uuid::new_v4();
    let user = Uuid::new_v4();
    let user_other = Uuid::new_v4();
    let device = Uuid::new_v4();
    let lot = Uuid::new_v4();
    let pubkey = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
    for org_id in [org, other_org] {
        sqlx::query("insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519) values($1,$2,'Synthetic','MINE',$3)")
            .bind(org_id).bind(format!("did:web:demo.invalid:{org_id}")).bind(pubkey)
            .execute(&pool).await.unwrap();
    }
    sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name) values($1,$2,$3,'test-only','Synthetic driver')")
        .bind(user).bind(org).bind(format!("{user}@demo.invalid")).execute(&pool).await.unwrap();
    sqlx::query(
        "insert into public.user_device_keys(user_id,device_id,pubkey_ed25519) values ($1,$2,$3)",
    )
    .bind(user)
    .bind(device)
    .bind(pubkey)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("insert into public.lots(id,org_id,driver_user_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic) values ($1,$2,$3,'MN-CU-2026-0032','MV-54321',$4,$5,true)")
        .bind(lot).bind(org).bind(user)
        .bind(json!({"type":"Polygon","coordinates":[[[104,42],[105,42],[105,44],[104,44],[104,42]]]}))
        .bind("a".repeat(64)).execute(&pool).await.unwrap();

    let contract = Uuid::new_v4();
    sqlx::query("insert into public.lot_contracts(id,lot_id,contract_ref_code,seller_org_id,buyer_org_id,terms_enc,terms_jcs_sha256,seller_sig,status) values ($1,$2,'SYNTHETIC-C-32',$3,$4,'fixture',$5,'test-only','ACTIVE')")
        .bind(contract).bind(lot).bind(org).bind(other_org).bind("3".repeat(64))
        .execute(&pool).await.unwrap();
    sqlx::query("insert into public.contract_milestones(contract_id,lot_id,assigned_role,assigned_user_id,milestone_code,status) values ($1,$2,'DRIVER',$3,'GPS_TRANSIT_VERIFIED','PENDING')")
        .bind(contract).bind(lot).bind(user).execute(&pool).await.unwrap();

    let time = (chrono::Utc::now() - chrono::Duration::days(2))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut payload = json!({
        "lot_id":lot,"device_id":device,"lat":43.17531458942117,
        "lon":104.24971123778887,"accuracy_m":5.123456789,"recorded_at_utc":time
    });
    let dir = std::env::temp_dir().join(format!("mineraproof-gps-{lot}"));
    std::fs::create_dir(&dir).unwrap();
    let key = dir.join("fixture.der");
    let message = dir.join("payload");
    std::fs::write(
        &key,
        hex::decode(concat!(
            "302e020100300506032b657004220420",
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"
        ))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(&message, passport_signing_message(&payload).unwrap()).unwrap();
    let signature = Command::new("openssl")
        .args(["pkeyutl", "-sign", "-rawin", "-keyform", "DER", "-inkey"])
        .arg(&key)
        .arg("-in")
        .arg(&message)
        .output()
        .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(signature.status.success());
    payload.as_object_mut().unwrap().remove("lot_id");
    payload["device_sig"] = json!(hex::encode(signature.stdout));

    let router = app(AppState::with_postgres(ApiConfig::default(), pool.clone()));
    let path = format!("/api/v1/lots/{lot}/gps");
    let driver = format!("demo:DRIVER:{user}:{org}");
    let request = |method: Method, token: Option<&str>, value: Option<&Value>| {
        let mut builder = Request::builder().method(method).uri(&path);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        if value.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        builder
            .body(
                value
                    .map(|v| Body::from(v.to_string()))
                    .unwrap_or_else(Body::empty),
            )
            .unwrap()
    };
    for expected in [StatusCode::CREATED, StatusCode::OK] {
        let response = router
            .clone()
            .oneshot(request(Method::POST, Some(&driver), Some(&payload)))
            .await
            .unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        assert_eq!(status, expected, "{}", String::from_utf8_lossy(&body));
    }
    let audit: i64 = sqlx::query_scalar(
        "select count(*) from public.audit_logs where lot_id=$1 and event_type='GPS_CHECKPOINT'",
    )
    .bind(lot)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
    let transit: String = sqlx::query_scalar("select status from public.contract_milestones where contract_id=$1 and milestone_code='GPS_TRANSIT_VERIFIED'")
        .bind(contract).fetch_one(&pool).await.unwrap();
    assert_eq!(
        transit, "PENDING",
        "one signed point inside the mine cannot establish a route"
    );
    for (token, expected) in [
        (None, StatusCode::UNAUTHORIZED),
        (
            Some(format!("demo:DRIVER:{user_other}:{org}")),
            StatusCode::FORBIDDEN,
        ),
        (
            Some(format!("demo:MINE_OPERATOR:{user_other}:{other_org}")),
            StatusCode::FORBIDDEN,
        ),
        (
            Some(format!("demo:CUSTOMS_BUYER:{user_other}:{org}")),
            StatusCode::FORBIDDEN,
        ),
        (
            Some(format!("demo:MINE_OPERATOR:{user_other}:{org}")),
            StatusCode::OK,
        ),
        (Some(driver.clone()), StatusCode::OK),
    ] {
        let response = router
            .clone()
            .oneshot(request(Method::GET, token.as_deref(), None))
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        if expected == StatusCode::OK {
            let body: Value =
                serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap())
                    .unwrap();
            let items = body["items"].as_array().unwrap();
            assert_eq!(items.len(), 1);
            assert!(items[0].get("device_sig").is_none());
            assert!(items[0].get("driver_user_id").is_none());
        }
    }
    let direct: bool = sqlx::query_scalar(
        "select has_table_privilege('authenticated','public.gps_checkpoints','select,insert')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!direct);

    let operator_id = Uuid::new_v4();
    sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name) values($1,$2,$3,'test-only','Synthetic route planner')")
        .bind(operator_id).bind(org).bind(format!("{operator_id}@demo.invalid")).execute(&pool).await.unwrap();
    let operator = format!("demo:MINE_OPERATOR:{operator_id}:{org}");
    let route_path = format!("{path}/route");
    let assess_path = format!("{path}/assess");
    let send = |target: String, method: Method, token: String, value: Option<Value>| {
        let router = router.clone();
        async move {
            let mut request = Request::builder()
                .method(method)
                .uri(target)
                .header("authorization", format!("Bearer {token}"));
            if value.is_some() {
                request = request.header("content-type", "application/json");
            }
            let request = request
                .body(
                    value
                        .map(|x| Body::from(x.to_string()))
                        .unwrap_or_else(Body::empty),
                )
                .unwrap();
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let body = serde_json::from_slice::<Value>(
                &to_bytes(response.into_body(), 8192).await.unwrap(),
            )
            .unwrap();
            (status, body)
        }
    };
    let coordinates = json!([[104.0, 43.0], [104.018, 43.0]]);
    let now = chrono::DateTime::from_timestamp(chrono::Utc::now().timestamp(), 0).unwrap();
    let utc =
        |t: chrono::DateTime<chrono::Utc>| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let payload_for_plan = |starts, ends| {
        json!({
            "action":"PLAN_GPS_ROUTE_V1","lot_id":lot,"driver_user_id":user,
            "coordinates":coordinates,"starts_at_utc":utc(starts),"ends_at_utc":utc(ends),
            "corridor_m":150,"max_gap_seconds":60
        })
    };
    let future = payload_for_plan(
        now + chrono::Duration::minutes(1),
        now + chrono::Duration::minutes(5),
    );
    let mut request_body = future.clone();
    let object = request_body.as_object_mut().unwrap();
    object.remove("action");
    object.remove("lot_id");
    object.insert("route_sig".to_owned(), json!(sign(&future)));
    let (status, body) = send(
        route_path.clone(),
        Method::POST,
        operator.clone(),
        Some(request_body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["assigned_driver_user_id"], json!(user));
    let (status, body) = send(assess_path.clone(), Method::POST, operator.clone(), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "GPS_ROUTE_WINDOW_STILL_OPEN");
    assert_eq!(
        send(
            route_path.clone(),
            Method::POST,
            driver.clone(),
            Some(request_body)
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    // Seed the same kind of correctly signed plan with a historical clock in
    // the isolated DB; the production POST intentionally rejects backdating.
    let starts = now - chrono::Duration::hours(1);
    let ends = starts + chrono::Duration::minutes(2);
    let historical = payload_for_plan(starts, ends);
    let historical_sig = sign(&historical);
    let historical_hash = mineraproof_trust_core::sha256_hex(
        &mineraproof_trust_core::canonicalize(&historical).unwrap(),
    );
    let plan = Uuid::new_v4();
    sqlx::query("insert into public.gps_route_plans
        (id,lot_id,driver_user_id,operator_user_id,coordinates,starts_at_utc,ends_at_utc,corridor_m,max_gap_seconds,plan_sha256,signed_payload,route_sig,created_at)
      values($1,$2,$3,$4,$5,$6,$7,150,60,$8,$9,$10,$11)")
        .bind(plan).bind(lot).bind(user).bind(operator_id).bind(&coordinates).bind(starts).bind(ends)
        .bind(historical_hash).bind(historical).bind(historical_sig).bind(starts-chrono::Duration::minutes(5))
        .execute(&pool).await.unwrap();
    sqlx::query("update public.lots set gps_route_plan_id=$2 where id=$1")
        .bind(lot)
        .bind(plan)
        .execute(&pool)
        .await
        .unwrap();

    let submit = |lon, lat, seconds| {
        let mut point = json!({
            "lot_id":lot,"device_id":device,"lon":lon,"lat":lat,"accuracy_m":8.0,
            "recorded_at_utc":utc(starts + chrono::Duration::seconds(seconds))
        });
        let signature = sign(&point);
        point.as_object_mut().unwrap().remove("lot_id");
        point["device_sig"] = json!(signature);
        send(path.clone(), Method::POST, driver.clone(), Some(point))
    };
    let (status, body) = send(assess_path.clone(), Method::POST, operator.clone(), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["checkpoint_count"], 0,
        "two-day-old point lies outside route window"
    );
    for (lon, seconds) in [(104.0, 0), (104.009, 30), (104.018, 60)] {
        let (status, body) = submit(lon, 43.0, seconds).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let (status, verified) = send(assess_path.clone(), Method::POST, operator.clone(), None).await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["status"], "VERIFIED");
    assert_eq!(verified["checkpoint_count"], 3);
    assert_eq!(
        send(assess_path.clone(), Method::POST, operator.clone(), None)
            .await
            .1,
        verified
    );
    assert_eq!(
        send(route_path.clone(), Method::GET, driver.clone(), None)
            .await
            .1["assessment"]["status"],
        "VERIFIED"
    );
    assert_eq!(
        send(
            route_path.clone(),
            Method::GET,
            format!("demo:CUSTOMS_BUYER:{user_other}:{other_org}"),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    let (status, body) = submit(104.011, 43.02, 45).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(
        send(route_path, Method::GET, driver, None).await.1["assessment"],
        Value::Null
    );
    let (status, rejected) = send(assess_path, Method::POST, operator, None).await;
    assert_eq!(status, StatusCode::OK, "{rejected}");
    assert_eq!(rejected["status"], "INSUFFICIENT_EVIDENCE");
    assert!(
        rejected["reasons"]
            .as_array()
            .unwrap()
            .contains(&json!("OUTSIDE_PLANNED_CORRIDOR"))
    );
}
