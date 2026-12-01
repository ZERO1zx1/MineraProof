use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use mineraproof_api_gateway::{ApiConfig, AppState, app};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires MINERAPROOF_GPS_TEST_DATABASE_URL (disposable DB)"]
async fn public_pdf_history_recognizes_replacement_and_void_without_leaking_drafts() {
    let url = std::env::var("MINERAPROOF_GPS_TEST_DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    let db: String = sqlx::query_scalar("select current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(db, "mineraproof_gps_test", "refusing a non-test database");
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .unwrap();
    let org = Uuid::new_v4();
    let lot = Uuid::new_v4();
    sqlx::query("insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519) values ($1,$2,'Synthetic','MINE',$3)")
        .bind(org).bind(format!("did:web:demo.invalid:{org}")).bind("0".repeat(64)).execute(&pool).await.unwrap();
    sqlx::query(
        "insert into public.lots(id,org_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic,status,latest_revision,effective_revision) values ($1,$2,'MN-CU-2026-0033','MV-54322',$3,$4,true,'ANCHORED_EFFECTIVE',3,2)"
    ).bind(lot).bind(org).bind(json!({"type":"Polygon","coordinates":[]})).bind("7".repeat(64)).execute(&pool).await.unwrap();
    let old = "a".repeat(64);
    let current = "b".repeat(64);
    let draft = "c".repeat(64);
    for (rev_num, pdf, state) in [
        (1, &old, "ANCHORED_EFFECTIVE"),
        (2, &current, "ANCHORED_EFFECTIVE"),
        (3, &draft, "QUEUED_FOR_ANCHOR"),
    ] {
        sqlx::query(r#"insert into public.lot_revisions
            (lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,lab_pdf_sha256,
             wrapped_dek,kek_version,nonce_12b,ciphertext_uri,mine_sig,state,anchor_tx_hash,anchor_block)
            values ($1,$2,$3,$4,'22.3500',$5,'x',1,$6,'private-file-uri','sample-signature',
                    $7::public.revision_state,$8,$9)"#)
          .bind(lot).bind(rev_num).bind("3".repeat(64)).bind(format!("{rev_num:064x}"))
          .bind(pdf).bind(vec![0u8;12]).bind(state)
          .bind((rev_num != 3).then_some(format!("0x{rev_num:064x}")))
          .bind((rev_num != 3).then_some(12i64 + i64::from(rev_num)))
          .execute(&pool).await.unwrap();
    }
    let router = app(AppState::with_postgres(ApiConfig::default(), pool.clone()));
    let fetch = || async {
        let response = router
            .clone()
            .oneshot(
                Request::get("/api/v1/public/passport/MN-CU-2026-0033/pdf-revisions")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
        serde_json::from_slice::<Value>(&body).unwrap()
    };
    assert_eq!(
        fetch().await,
        json!({"lotCode":"MN-CU-2026-0033","truncated":false,"items":[
            {"revision":2,"sha256":current,"state":"VERIFIED"}, {"revision":1,"sha256":old,"state":"SUPERSEDED"}
        ]})
    );
    sqlx::query("update public.lots set status='VOIDED' where id=$1")
        .bind(lot)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        fetch().await,
        json!({"lotCode":"MN-CU-2026-0033","truncated":false,"items":[
            {"revision":2,"sha256":current,"state":"VOID"}, {"revision":1,"sha256":old,"state":"SUPERSEDED"}
        ]})
    );
}

#[tokio::test]
#[ignore = "requires MINERAPROOF_GPS_TEST_DATABASE_URL (disposable DB)"]
async fn manual_lab_draft_requires_named_assignee_and_no_gemini() {
    use axum::{Json, Router, extract::Multipart, routing::post};
    use mineraproof_trust_core::sha256_hex;
    let url = std::env::var("MINERAPROOF_GPS_TEST_DATABASE_URL").unwrap();
    let pool = PgPoolOptions::new().connect(&url).await.unwrap();
    let db: String = sqlx::query_scalar("select current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(db, "mineraproof_gps_test");
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .unwrap();
    let lot = Uuid::new_v4();
    let contract = Uuid::new_v4();
    let lab = Uuid::new_v4();
    let other = Uuid::new_v4();
    let mine = Uuid::new_v4();
    let buyer = Uuid::new_v4();
    let lab_org = Uuid::new_v4();
    for (org, kind) in [(mine, "MINE"), (buyer, "BUYER_CUSTOMS"), (lab_org, "LAB")] {
        sqlx::query("insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519) values ($1,$2,'Synthetic',$3::public.org_type,$4)")
            .bind(org).bind(format!("did:web:demo.invalid:{org}")).bind(kind).bind("0".repeat(64))
            .execute(&pool).await.unwrap();
    }
    for user in [lab, other] {
        sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name) values ($1,$2,$3,'test-only','Synthetic tester')")
            .bind(user).bind(lab_org).bind(format!("{user}@demo.invalid")).execute(&pool).await.unwrap();
        sqlx::query("insert into public.user_roles(user_id,role) values ($1,'LAB_AUDITOR')")
            .bind(user)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("insert into public.lots(id,org_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic) values ($1,$2,'MN-CU-2026-0034','MV-54323',$3,$4,true)")
        .bind(lot).bind(mine).bind(json!({"type":"Polygon","coordinates":[]})).bind("7".repeat(64))
        .execute(&pool).await.unwrap();
    sqlx::query("insert into public.lot_contracts(id,lot_id,contract_ref_code,seller_org_id,buyer_org_id,terms_enc,terms_jcs_sha256,seller_sig,status) values ($1,$2,'SYNTHETIC-C-34',$3,$4,'fixture',$5,'test-only','ACTIVE')")
        .bind(contract).bind(lot).bind(mine).bind(buyer).bind("3".repeat(64))
        .execute(&pool).await.unwrap();
    sqlx::query("insert into public.contract_milestones(contract_id,lot_id,assigned_role,milestone_code,status) values ($1,$2,'LAB_AUDITOR','ASSAY_SIGNED','PENDING')")
        .bind(contract).bind(lot).execute(&pool).await.unwrap();

    let parser = Router::new().route(
        "/internal/validate-pdf",
        post(|mut input: Multipart| async move {
            let file = input.next_field().await.unwrap().unwrap();
            assert_eq!(file.name(), Some("file"));
            Json(json!({"sha256":sha256_hex(&file.bytes().await.unwrap())}))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let parser_task = tokio::spawn(async move { axum::serve(listener, parser).await.unwrap() });
    let router = app(AppState::with_postgres(
        ApiConfig {
            doc_parser_url: Some(format!("http://{addr}")),
            ai_assistant_url: None,
            ..ApiConfig::default()
        },
        pool.clone(),
    ));
    let pdf = "%PDF-1.4\n% synthetic integration input\n%%EOF";
    let body = format!(
        "--input\r\nContent-Disposition: form-data; name=\"file\"; filename=\"synthetic.pdf\"\r\nContent-Type: application/pdf\r\n\r\n{pdf}\r\n--input--\r\n"
    );
    let call = |user: Uuid, manual: bool| {
        router.clone().oneshot(
            Request::post(format!("/api/v1/lots/{lot}/assay-parse?manual={manual}"))
                .header(
                    "authorization",
                    format!("Bearer demo:LAB_AUDITOR:{user}:{lab_org}"),
                )
                .header("content-type", "multipart/form-data; boundary=input")
                .body(Body::from(body.clone()))
                .unwrap(),
        )
    };
    assert_eq!(
        call(lab, true).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("update public.contract_milestones set assigned_user_id=$2 where contract_id=$1")
        .bind(contract)
        .bind(lab)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        call(other, true).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(lab, false).await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let response = call(lab, true).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let draft: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(draft["manual"], true);
    assert_eq!(draft["pdf_sha256"], sha256_hex(pdf.as_bytes()));
    assert_eq!(draft["extracted_fields"], json!([]));
    parser_task.abort();
}
