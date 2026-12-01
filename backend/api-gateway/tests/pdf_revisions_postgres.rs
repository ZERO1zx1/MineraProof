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
        "insert into public.lots(id,org_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic,status,latest_revision,effective_revision) values ($1,$2,'MN-CU-2026-0033','MV-54322',$3,$4,true,'ANCHORED_EFFECTIVE',5,4)"
    ).bind(lot).bind(org).bind(json!({"type":"Polygon","coordinates":[]})).bind("7".repeat(64)).execute(&pool).await.unwrap();
    let old = "a".repeat(64);
    let current = "b".repeat(64);
    let draft = "c".repeat(64);
    for (rev_num, pdf, state) in [
        (1, &old, "SUPERSEDED"),
        (2, &current, "SUPERSEDED"),
        (3, &draft, "QUEUED_FOR_ANCHOR"),
        (4, &current, "ANCHORED_EFFECTIVE"),
        (5, &draft, "ANCHORED_EFFECTIVE"),
    ] {
        sqlx::query(r#"insert into public.lot_revisions
            (lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,lab_pdf_sha256,
             wrapped_dek,kek_version,nonce_12b,ciphertext_uri,mine_sig,lab_sig,state,anchor_tx_hash,anchor_block)
            values ($1,$2,$3,$4,'22.3500',$5,'x',1,$6,'private-file-uri','sample-signature',$10,
                    $7::public.revision_state,$8,$9)"#)
          .bind(lot).bind(rev_num).bind("3".repeat(64)).bind(format!("{rev_num:064x}"))
          .bind(pdf).bind(vec![0u8;12]).bind(state)
          .bind((rev_num != 3).then_some(format!("0x{rev_num:064x}")))
          .bind((rev_num != 3).then_some(12i64 + i64::from(rev_num)))
          .bind(if rev_num == 4 { "lab-2".to_string() } else { format!("lab-{rev_num}") })
          .execute(&pool).await.unwrap();
        if rev_num <= 3 {
            sqlx::query("insert into public.lot_assay_reports(lot_id,rev_num,sample_code,report_no,supersedes_report_no) values ($1,$2,'SYN-SAMPLE',$3,$4)")
                .bind(lot).bind(rev_num).bind(format!("SYN-R{rev_num}"))
                .bind((rev_num > 1).then(|| format!("SYN-R{}",rev_num-1)))
                .execute(&pool).await.unwrap();
        }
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
    let mine_user = Uuid::new_v4();
    let driver_user = Uuid::new_v4();
    let other_driver = Uuid::new_v4();
    let mine = Uuid::new_v4();
    let buyer = Uuid::new_v4();
    let lab_org = Uuid::new_v4();
    for (org, kind) in [(mine, "MINE"), (buyer, "BUYER_CUSTOMS"), (lab_org, "LAB")] {
        sqlx::query("insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519) values ($1,$2,'Synthetic',$3::public.org_type,$4)")
            .bind(org).bind(format!("did:web:demo.invalid:{org}")).bind(kind).bind("0".repeat(64))
            .execute(&pool).await.unwrap();
    }
    for (user, org, role) in [
        (lab, lab_org, "LAB_AUDITOR"),
        (other, lab_org, "LAB_AUDITOR"),
        (mine_user, mine, "MINE_OPERATOR"),
        (driver_user, mine, "DRIVER"),
        (other_driver, mine, "DRIVER"),
    ] {
        sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name) values ($1,$2,$3,'test-only','Synthetic tester')")
            .bind(user).bind(org).bind(format!("{user}@demo.invalid")).execute(&pool).await.unwrap();
        sqlx::query("insert into public.user_roles(user_id,role) values ($1,$2::public.app_role)")
            .bind(user)
            .bind(role)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("insert into public.lots(id,org_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic,latest_revision,driver_user_id) values ($1,$2,'MN-CU-2026-0034','MV-54323',$3,$4,true,1,$5)")
        .bind(lot).bind(mine).bind(json!({"type":"Polygon","coordinates":[]})).bind("7".repeat(64)).bind(driver_user)
        .execute(&pool).await.unwrap();
    sqlx::query("insert into public.lot_contracts(id,lot_id,contract_ref_code,seller_org_id,buyer_org_id,terms_enc,terms_jcs_sha256,seller_sig,status) values ($1,$2,'SYNTHETIC-C-34',$3,$4,'fixture',$5,'test-only','ACTIVE')")
        .bind(contract).bind(lot).bind(mine).bind(buyer).bind("3".repeat(64))
        .execute(&pool).await.unwrap();
    sqlx::query("insert into public.contract_milestones(contract_id,lot_id,assigned_role,milestone_code,status) values ($1,$2,'LAB_AUDITOR','ASSAY_SIGNED','PENDING')")
        .bind(contract).bind(lot).execute(&pool).await.unwrap();

    let signed_inputs = std::env::temp_dir().join(format!("minera-fixture-{}", Uuid::new_v4()));
    std::fs::create_dir(&signed_inputs).unwrap();
    struct RemoveFixture(std::path::PathBuf);
    impl Drop for RemoveFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let fixture = RemoveFixture(signed_inputs);
    let key = fixture.0.join("fixture.pem");
    assert!(
        std::process::Command::new("openssl")
            .args(["genpkey", "-algorithm", "ED25519", "-out"])
            .arg(&key)
            .status()
            .unwrap()
            .success()
    );
    let pk = std::process::Command::new("openssl")
        .args(["pkey", "-pubout", "-outform", "DER", "-in"])
        .arg(&key)
        .output()
        .unwrap();
    assert!(pk.status.success());
    sqlx::query("update public.users set device_pubkey_ed25519=$2 where id=any($1)")
        .bind(vec![lab, other, mine_user, driver_user])
        .bind(hex::encode(&pk.stdout[pk.stdout.len() - 32..]))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(r#"insert into public.lot_revisions
        (lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,wrapped_dek,kek_version,nonce_12b,ciphertext_uri,mine_sig,state)
        values($1,1,$2,$3,'21.0000','fixture',1,$4,'fixture','fixture','QUEUED_FOR_ANCHOR')"#)
        .bind(lot).bind("0".repeat(64)).bind("7".repeat(64)).bind(vec![0u8;12]).execute(&pool).await.unwrap();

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
            kms_kek: Some([5u8; 32]),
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
    let fields = json!([
        {"key":"sample_id","value":"SYN-SAMPLE-34"}, {"key":"report_id","value":"SYN-R1"},
        {"key":"cu_grade_pct","value":"28.4100"}, {"key":"moisture_pct","value":"7.2500"}
    ]);
    let boxes = json!([]);
    let approved = sha256_hex(
        &mineraproof_trust_core::canonicalize(&json!({"extracted_fields":fields,"box_2d":boxes}))
            .unwrap(),
    );
    let signed = json!({"event":"ASSAY_SIGNED","lot_id":lot,"draft_id":draft["draft_id"],
        "lab_pdf_sha256":draft["pdf_sha256"],"approved_json_sha256":approved,"extracted_fields":fields,"box_2d":boxes});
    let input_path = fixture.0.join("message");
    std::fs::write(
        &input_path,
        mineraproof_trust_core::passport_signing_message(&signed).unwrap(),
    )
    .unwrap();
    let signature = std::process::Command::new("openssl")
        .args(["pkeyutl", "-sign", "-rawin", "-inkey"])
        .arg(&key)
        .arg("-in")
        .arg(&input_path)
        .output()
        .unwrap();
    assert!(signature.status.success());
    let submit = |sig: String| {
        let request = json!({"draft_id":draft["draft_id"],"approved_json_sha256":approved,
            "approved_fields":fields,"box_2d":boxes,"lab_sig":sig});
        router.clone().oneshot(
            Request::post(format!("/api/v1/lots/{lot}/assay-sign"))
                .header(
                    "authorization",
                    format!("Bearer demo:LAB_AUDITOR:{lab}:{lab_org}"),
                )
                .header("content-type", "application/json")
                .body(Body::from(request.to_string()))
                .unwrap(),
        )
    };
    assert_eq!(
        submit("0".repeat(128)).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let draft_id = Uuid::parse_str(draft["draft_id"].as_str().unwrap()).unwrap();
    let consumed = || {
        sqlx::query_scalar::<_, bool>(
            "select consumed_at is not null from public.assay_drafts where id=$1",
        )
        .bind(draft_id)
        .fetch_one(&pool)
    };
    assert!(!consumed().await.unwrap());
    let denied = submit(hex::encode(&signature.stdout)).await.unwrap();
    assert_eq!(denied.status(), StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&to_bytes(denied.into_body(), 4096).await.unwrap())
            .unwrap()["code"],
        "SAMPLE_CUSTODY_NOT_ACCEPTED_BY_LAB"
    );
    assert!(!consumed().await.unwrap());

    let root = format!("/api/v1/lots/{lot}/samples");
    let sample = "SYN-SAMPLE-34";
    let path = format!("{root}/{sample}");
    let mine_token = format!("demo:MINE_OPERATOR:{mine_user}:{mine}");
    let driver_token = format!("demo:DRIVER:{driver_user}:{mine}");
    let lab_token = format!("demo:LAB_AUDITOR:{lab}:{lab_org}");
    let outsider_token = format!("demo:LAB_AUDITOR:{other}:{lab_org}");
    let sign_payload = |signed_payload: &Value| {
        std::fs::write(
            &input_path,
            mineraproof_trust_core::passport_signing_message(signed_payload).unwrap(),
        )
        .unwrap();
        let signed = std::process::Command::new("openssl")
            .args(["pkeyutl", "-sign", "-rawin", "-inkey"])
            .arg(&key)
            .arg("-in")
            .arg(&input_path)
            .output()
            .unwrap();
        assert!(signed.status.success());
        hex::encode(signed.stdout)
    };
    let assign_driver = |assignee: Uuid| {
        let sig = sign_payload(&json!({"lot_id":lot,"driver_user_id":assignee}));
        router.clone().oneshot(
            Request::post(format!("/api/v1/lots/{lot}/assign-driver"))
                .header("authorization", format!("Bearer {mine_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"driver_user_id":assignee,"assign_sig":sig}).to_string(),
                ))
                .unwrap(),
        )
    };
    let custody = |uri: String, token: &str, event: &str, fields: Value| {
        let mut signed_payload = fields.clone();
        signed_payload["event"] = json!(event);
        signed_payload["lot_id"] = json!(lot);
        signed_payload["sample_code"] = json!(sample);
        let mut payload = fields;
        payload["signature"] = json!(sign_payload(&signed_payload));
        router.clone().oneshot(
            Request::post(uri)
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
    };
    let response = custody(
        root.clone(),
        &mine_token,
        "SAMPLE_REGISTERED",
        json!({"sample_code":sample,"seal_code":"SYN-SEAL-34"}),
    )
    .await
    .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let driver_offer = Uuid::new_v4();
    let driver_offer_body = json!({"to_user_id":driver_user,"offer_id":driver_offer});
    assert_eq!(
        custody(
            format!("{path}/offer"),
            &mine_token,
            "SAMPLE_TRANSFER_OFFERED",
            driver_offer_body
        )
        .await
        .unwrap()
        .status(),
        StatusCode::CREATED
    );
    let pending_block = assign_driver(other_driver).await.unwrap();
    assert_eq!(pending_block.status(), StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&to_bytes(pending_block.into_body(), 4096).await.unwrap())
            .unwrap()["code"],
        "DRIVER_HAS_OPEN_CUSTODY_OFFER"
    );
    assert_eq!(
        custody(
            format!("{path}/accept"),
            &lab_token,
            "SAMPLE_TRANSFER_ACCEPTED",
            json!({"offer_id":driver_offer})
        )
        .await
        .unwrap()
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        custody(
            format!("{path}/accept"),
            &driver_token,
            "SAMPLE_TRANSFER_ACCEPTED",
            json!({"offer_id":driver_offer})
        )
        .await
        .unwrap()
        .status(),
        StatusCode::OK
    );
    let holder_block = assign_driver(other_driver).await.unwrap();
    assert_eq!(holder_block.status(), StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&to_bytes(holder_block.into_body(), 4096).await.unwrap())
            .unwrap()["code"],
        "DRIVER_HOLDS_CUSTODY_SAMPLE"
    );
    assert_eq!(
        assign_driver(driver_user).await.unwrap().status(),
        StatusCode::OK
    );
    let cancelled = Uuid::new_v4();
    let cancelled_body = json!({"to_user_id":lab,"offer_id":cancelled});
    assert_eq!(
        custody(
            format!("{path}/offer"),
            &driver_token,
            "SAMPLE_TRANSFER_OFFERED",
            cancelled_body.clone()
        )
        .await
        .unwrap()
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        custody(
            format!("{path}/cancel"),
            &driver_token,
            "SAMPLE_TRANSFER_CANCELLED",
            json!({"offer_id":cancelled})
        )
        .await
        .unwrap()
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        custody(
            format!("{path}/offer"),
            &driver_token,
            "SAMPLE_TRANSFER_OFFERED",
            cancelled_body
        )
        .await
        .unwrap()
        .status(),
        StatusCode::CONFLICT
    );
    let lab_offer = Uuid::new_v4();
    assert_eq!(
        custody(
            format!("{path}/offer"),
            &driver_token,
            "SAMPLE_TRANSFER_OFFERED",
            json!({"to_user_id":lab,"offer_id":lab_offer})
        )
        .await
        .unwrap()
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        custody(
            format!("{path}/accept"),
            &outsider_token,
            "SAMPLE_TRANSFER_ACCEPTED",
            json!({"offer_id":lab_offer})
        )
        .await
        .unwrap()
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        custody(
            format!("{path}/accept"),
            &lab_token,
            "SAMPLE_TRANSFER_ACCEPTED",
            json!({"offer_id":lab_offer})
        )
        .await
        .unwrap()
        .status(),
        StatusCode::OK
    );
    let history = router
        .clone()
        .oneshot(
            Request::get(&path)
                .header("authorization", format!("Bearer {lab_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(history.status(), StatusCode::OK);
    let history: Value =
        serde_json::from_slice(&to_bytes(history.into_body(), 16_384).await.unwrap()).unwrap();
    assert_eq!(history["holder_user_id"], json!(lab));
    assert_eq!(history["events"].as_array().unwrap().len(), 7);
    assert_eq!(
        assign_driver(other_driver).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(
        assign_driver(driver_user).await.unwrap().status(),
        StatusCode::OK
    );
    assert!(
        sqlx::query("update public.sample_custody_events set event=event where lot_id=$1")
            .bind(lot)
            .execute(&pool)
            .await
            .is_err()
    );

    let response = submit(hex::encode(&signature.stdout)).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    assert!(consumed().await.unwrap());
    let projection = sqlx::query_as::<_, (String, String, String, String, i32)>(
        r#"select r.cu_grade_pct,r.moisture_pct,a.sample_code,a.report_no,a.custody_acceptance_seq
        from public.lot_revisions r join public.lot_assay_reports a using(lot_id,rev_num)
        where r.lot_id=$1 and r.rev_num=2"#,
    )
    .bind(lot)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        projection,
        (
            "28.4100".into(),
            "7.2500".into(),
            "SYN-SAMPLE-34".into(),
            "SYN-R1".into(),
            7,
        )
    );
    assert_eq!(
        submit(hex::encode(&signature.stdout))
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    let buyer_user = Uuid::new_v4();
    sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name,device_pubkey_ed25519) values ($1,$2,$3,'test-only','Synthetic buyer',$4)")
        .bind(buyer_user).bind(buyer).bind(format!("{buyer_user}@demo.invalid"))
        .bind(hex::encode(&pk.stdout[pk.stdout.len()-32..])).execute(&pool).await.unwrap();
    let buyer_auth = format!("Bearer demo:CUSTOMS_BUYER:{buyer_user}:{buyer}");
    // Model a chain worker's state changes without a live chain, using
    // the real database transitions and real lab assay above.
    sqlx::query("update public.lot_revisions set state='ANCHOR_SUBMITTED',anchor_tx_hash=$2 where lot_id=$1 and rev_num=2")
        .bind(lot).bind(format!("0x{}", "3".repeat(64))).execute(&pool).await.unwrap();
    sqlx::query("update public.lot_revisions set state='ANCHORED_EFFECTIVE',anchor_block=42 where lot_id=$1 and rev_num=2")
        .bind(lot).execute(&pool).await.unwrap();
    sqlx::query(
        "update public.lots set status='ANCHORED_EFFECTIVE',effective_revision=2 where id=$1",
    )
    .bind(lot)
    .execute(&pool)
    .await
    .unwrap();
    let review = router
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/lots/{lot}/export-gate"))
                .header("authorization", &buyer_auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(review.status(), StatusCode::OK);
    let review: Value =
        serde_json::from_slice(&to_bytes(review.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(review["assay_sha256"], draft["pdf_sha256"]);
    let export = |rev: i32, hash: Value, decision: &str| {
        let mut signed = json!({"event":"EXPORT_GATE_DECISION_V2","lot_id":lot,"expected_revision":rev,
            "expected_revision_sha256":hash,"expected_assay_sha256":review["assay_sha256"],
            "decision":decision,"reason_code":"SYNTHETIC_TEST","note":null});
        std::fs::write(
            &input_path,
            mineraproof_trust_core::passport_signing_message(&signed).unwrap(),
        )
        .unwrap();
        let sig = std::process::Command::new("openssl")
            .args(["pkeyutl", "-sign", "-rawin", "-inkey"])
            .arg(&key)
            .arg("-in")
            .arg(&input_path)
            .output()
            .unwrap();
        assert!(sig.status.success());
        let body = signed.as_object_mut().unwrap();
        body.remove("event");
        body.remove("lot_id");
        body.insert("buyer_sig".into(), json!(hex::encode(sig.stdout)));
        router.clone().oneshot(
            Request::post(format!("/api/v1/lots/{lot}/export-gate"))
                .header("authorization", &buyer_auth)
                .header("content-type", "application/json")
                .body(Body::from(signed.to_string()))
                .unwrap(),
        )
    };
    let stale = export(2, json!("e".repeat(64)), "APPROVE").await.unwrap();
    assert_eq!(stale.status(), StatusCode::CONFLICT);
    let bytes = to_bytes(stale.into_body(), 4096).await.unwrap();
    assert!(
        String::from_utf8_lossy(&bytes).contains("EXPORT_REVIEW_STALE"),
        "{:?}",
        bytes
    );
    let incomplete = export(2, review["revision_sha256"].clone(), "APPROVE")
        .await
        .unwrap();
    assert_eq!(incomplete.status(), StatusCode::CONFLICT);
    let bytes = to_bytes(incomplete.into_body(), 4096).await.unwrap();
    assert!(
        String::from_utf8_lossy(&bytes).contains("LOT_NOT_VERIFIED"),
        "{:?}",
        bytes
    );
    let decisions: i64 = sqlx::query_scalar(
        "select count(*) from public.export_decisions where lot_id=$1 and decision='APPROVE'",
    )
    .bind(lot)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(decisions, 0);
    // Fixture completeness for the V2 decision; GPS assessment itself is
    // covered in its own API integration test, without a live energy registry.
    let next_hash = "f".repeat(64);
    sqlx::query(
        r#"insert into public.lot_revisions
      (lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,lab_pdf_sha256,lab_sig,energy_sig,
       wrapped_dek,kek_version,nonce_12b,ciphertext_uri,mine_sig,state,anchor_tx_hash,anchor_block)
      select lot_id,3,jcs_sha256,$2,net_weight_t,lab_pdf_sha256,lab_sig,'synthetic-energy',
             wrapped_dek,kek_version,nonce_12b,'fixture',mine_sig,'ANCHORED_EFFECTIVE',$3,43
      from public.lot_revisions where lot_id=$1 and rev_num=2"#,
    )
    .bind(lot)
    .bind(&next_hash)
    .bind(format!("0x{}", "4".repeat(64)))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "update public.lots set curr_hash=$2,latest_revision=3,effective_revision=3 where id=$1",
    )
    .bind(lot)
    .bind(&next_hash)
    .execute(&pool)
    .await
    .unwrap();
    for (milestone, role) in [
        ("LOT_SEALED", "MINE_OPERATOR"),
        ("GPS_TRANSIT_VERIFIED", "DRIVER"),
        ("IREC_ATTACHED", "ENERGY_PROVIDER"),
    ] {
        sqlx::query("insert into public.contract_milestones(contract_id,lot_id,assigned_role,milestone_code,status) values ($1,$2,$3::public.app_role,$4,'COMPLETED')")
            .bind(contract).bind(lot).bind(role).bind(milestone).execute(&pool).await.unwrap();
    }
    let plan = Uuid::new_v4();
    let assessment = "9".repeat(64);
    sqlx::query(
        r#"insert into public.gps_route_plans
           (id,lot_id,driver_user_id,operator_user_id,coordinates,starts_at_utc,ends_at_utc,
            corridor_m,max_gap_seconds,plan_sha256,signed_payload,route_sig,created_at)
           values($1,$2,$3,$4,$5,now()-interval '1 hour',now()-interval '30 minutes',
                  150,300,$6,'{}'::jsonb,'synthetic',now()-interval '2 hours')"#,
    )
    .bind(plan)
    .bind(lot)
    .bind(driver_user)
    .bind(mine_user)
    .bind(json!([[104.0, 43.0], [104.02, 43.0]]))
    .bind("8".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("update public.lots set gps_route_plan_id=$2 where id=$1")
        .bind(lot)
        .bind(plan)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into public.gps_route_assessments(route_plan_id,assessed_by,checkpoint_count,assessment_sha256) values($1,$2,3,$3)",
    )
    .bind(plan).bind(mine_user).bind(&assessment).execute(&pool).await.unwrap();
    sqlx::query(
        "update public.contract_milestones set assigned_user_id=$2,evidence_sig_hash=$3 where lot_id=$1 and milestone_code='GPS_TRANSIT_VERIFIED'",
    )
    .bind(lot).bind(driver_user).bind(&assessment).execute(&pool).await.unwrap();
    let response = export(3, json!(next_hash), "APPROVE").await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let stored = sqlx::query_as::<_,(i32,i16,String,String)>("select rev_num,signature_version,decision_revision_sha256::text,decision_assay_sha256::text from public.export_decisions where lot_id=$1")
        .bind(lot).fetch_one(&pool).await.unwrap();
    assert_eq!(
        stored,
        (
            3,
            2,
            next_hash.clone(),
            draft["pdf_sha256"].as_str().unwrap().into()
        )
    );
    let hold = export(3, json!(next_hash), "HOLD").await.unwrap();
    assert_eq!(hold.status(), StatusCode::OK);
    sqlx::query(
        "update public.contract_milestones set status='DISPUTED'
         where lot_id=$1 and milestone_code='GPS_TRANSIT_VERIFIED'",
    )
    .bind(lot)
    .execute(&pool)
    .await
    .unwrap();
    let wrong_block = export(2, json!(next_hash), "BLOCK").await.unwrap();
    assert_eq!(wrong_block.status(), StatusCode::CONFLICT);
    let block = export(3, json!(next_hash), "BLOCK").await.unwrap();
    let status = block.status();
    let bytes = to_bytes(block.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let block_json: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(block_json["status"], "VOIDED");
    assert_eq!(block_json["revocation_anchor_status"], "LOCAL_ONLY");
    let persisted: (String, i32, String, String) = sqlx::query_as(
        "select l.status::text,l.effective_revision,r.state::text,v.status
         from public.lots l join public.lot_revisions r on r.lot_id=l.id and r.rev_num=l.effective_revision
         join public.chain_revocations v on v.lot_id=l.id where l.id=$1",
    )
    .bind(lot)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        persisted,
        ("VOIDED".into(), 3, "REVOKED".into(), "LOCAL_ONLY".into())
    );
    let passport = router
        .clone()
        .oneshot(
            Request::get("/api/v1/public/passport/MN-CU-2026-0034")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = passport.status();
    let bytes = to_bytes(passport.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let passport: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(passport["status"], "VOIDED");
    assert_eq!(passport["revocationAnchorStatus"], "LOCAL_ONLY");
    assert!(passport["labPdfSha256"].is_null());
    assert!(passport.get("revocationTxHash").is_none());
    parser_task.abort();
}
