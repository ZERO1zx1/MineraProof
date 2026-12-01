use alloy::{
    network::{EthereumWallet, TransactionBuilder},
    primitives::{Address, B256, Bytes, U256},
    providers::{Provider, ProviderBuilder},
    rpc::types::TransactionRequest,
    signers::local::PrivateKeySigner,
    sol,
    sol_types::SolValue,
};
use mineraproof_chain_anchor::revocation;
use mineraproof_trust_core::sha256;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

sol! {
    #[sol(rpc)]
    interface AnchorFixture {
        function anchorLot(bytes32 lotIdHash,uint64 rev,bytes32 docHash,bytes32 geoHash,uint8 status) external;
        function voidLot(bytes32 lotIdHash,uint64 rev,bytes32 reasonHash) external;
        function voidCommitments(bytes32 lotIdHash,uint64 rev)
          external view returns (bytes32 reasonHash,uint256 blockNumber);
    }
}

async fn make_due(pool: &PgPool, lot: Uuid) {
    sqlx::query("update public.chain_revocations set next_check_at=now() where lot_id=$1")
        .bind(lot)
        .execute(pool)
        .await
        .unwrap();
}

async fn state(pool: &PgPool, lot: Uuid) -> (String, i32, String, Option<String>) {
    sqlx::query_as(
        "select l.status::text,l.effective_revision,v.status,v.tx_hash from public.lots l
         join public.chain_revocations v on v.lot_id=l.id where l.id=$1",
    )
    .bind(lot)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Anvil; see chain-anchor README"]
async fn terminal_void_recovers_from_crash_and_chain_reorg() {
    let db_url = std::env::var("MINERAPROOF_VOID_TEST_DB_URL").unwrap();
    let rpc_url = std::env::var("MINERAPROOF_VOID_TEST_RPC_URL").unwrap();
    assert!(
        db_url.starts_with("postgresql://void_test@127.0.0.1:")
            && db_url.ends_with("/mineraproof_void_test")
            && rpc_url.starts_with("http://127.0.0.1:")
            && rpc_url["http://127.0.0.1:".len()..].parse::<u16>().is_ok(),
        "never run this mutating test outside the disposable local fixture"
    );
    let pool = PgPoolOptions::new().connect(&db_url).await.unwrap();
    let db: String = sqlx::query_scalar("select current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(db, "mineraproof_void_test");
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .unwrap();
    let signer: PrivateKeySigner = std::env::var("MINERAPROOF_VOID_TEST_SIGNER")
        .unwrap()
        .parse()
        .unwrap();
    let signer_address = signer.address();
    let provider = ProviderBuilder::new()
        .disable_recommended_fillers()
        .with_gas_estimation()
        .with_simple_nonce_management()
        .fetch_chain_id()
        .wallet(EthereumWallet::from(signer))
        .connect(&rpc_url)
        .await
        .unwrap();
    assert_eq!(provider.get_chain_id().await.unwrap(), 31337);
    let source =
        std::fs::read_to_string(std::env::var("MINERAPROOF_VOID_TEST_CONTRACT_BIN").unwrap())
            .unwrap();
    let mut deploy = hex::decode(source.trim()).unwrap();
    deploy.extend((signer_address, signer_address).abi_encode());
    let deployed = provider
        .send_transaction(
            TransactionRequest::default()
                .with_from(signer_address)
                .with_deploy_code(Bytes::from(deploy)),
        )
        .await
        .unwrap()
        .get_receipt()
        .await
        .unwrap();
    assert!(deployed.status());
    let address: Address = deployed.contract_address.unwrap();
    let contract = AnchorFixture::new(address, &provider);

    let (org, actor, lot) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let lot_hash = B256::from(sha256(lot.as_bytes()));
    sqlx::query(
        "insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519)
         values($1,$2,'Synthetic','BUYER_CUSTOMS',$3)",
    )
    .bind(org)
    .bind(format!("did:web:demo.invalid:{org}"))
    .bind("0".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("insert into public.users(id,org_id,email,password_phc,full_name) values ($1,$2,$3,'test-only','Synthetic')")
        .bind(actor).bind(org).bind(format!("{actor}@demo.invalid")).execute(&pool).await.unwrap();
    sqlx::query(
        "insert into public.lots(id,org_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic,status,latest_revision,effective_revision)
         values($1,$2,'MN-CU-2026-0666','MV-54322',$3,$4,false,'ANCHORED_EFFECTIVE',2,2)",
    )
    .bind(lot)
    .bind(org)
    .bind(json!({"type":"Polygon","coordinates":[]}))
    .bind("7".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    let seller = Uuid::new_v4();
    sqlx::query(
        "insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519)
         values($1,$2,'Synthetic','MINE',$3)",
    )
    .bind(seller)
    .bind(format!("did:web:demo.invalid:{seller}"))
    .bind("0".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into public.lot_contracts(lot_id,contract_ref_code,seller_org_id,buyer_org_id,
          terms_enc,terms_jcs_sha256,seller_sig,status)
         values($1,'VOID-TEST-0666',$2,$3,'fixture',$4,'test-only','ACTIVE')",
    )
    .bind(lot)
    .bind(seller)
    .bind(org)
    .bind("6".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    let assay_hash = "a".repeat(64);
    for rev in [1i32, 2] {
        let doc_hash = B256::from(U256::from(u64::try_from(rev).unwrap()).to_be_bytes::<32>());
        let pending = contract
            .anchorLot(lot_hash, rev.try_into().unwrap(), doc_hash, B256::ZERO, 1)
            .send()
            .await
            .unwrap();
        let receipt = pending.get_receipt().await.unwrap();
        assert!(receipt.status());
        sqlx::query(r#"insert into public.lot_revisions
            (lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,wrapped_dek,kek_version,nonce_12b,
             ciphertext_uri,mine_sig,state,anchor_tx_hash,anchor_block,anchor_block_hash,lab_pdf_sha256)
            values($1,$2,$3,$4,'1.00','x',1,$5,'fixture','fixture',$6::public.revision_state,$7,$8,$9,$10)"#)
            .bind(lot).bind(rev).bind("0".repeat(64)).bind(hex::encode(doc_hash))
            .bind(vec![0u8; 12]).bind(if rev == 1 {"SUPERSEDED"} else {"ANCHORED_EFFECTIVE"})
            .bind(format!("{:#x}",receipt.transaction_hash))
            .bind(i64::try_from(receipt.block_number.unwrap()).unwrap())
            .bind(format!("{:#x}",receipt.block_hash.unwrap())).bind(&assay_hash)
            .execute(&pool).await.unwrap();
    }
    let reason = B256::from([3u8; 32]);
    // Wrong/non-current revision and unanchored lot cannot be voided.
    assert!(contract.voidLot(lot_hash, 1, reason).call().await.is_err());
    assert!(
        contract
            .voidLot(B256::ZERO, 2, reason)
            .call()
            .await
            .is_err()
    );
    assert!(
        contract
            .voidLot(lot_hash, 2, B256::ZERO)
            .call()
            .await
            .is_err()
    );

    let snapshot: Value = provider
        .raw_request("evm_snapshot".into(), ())
        .await
        .unwrap();
    let mut transaction = pool.begin().await.unwrap();
    let decision: Uuid = sqlx::query_scalar(
        "insert into public.export_decisions(
            lot_id,rev_num,buyer_user_id,decision,reason_code,buyer_sig,
            signature_version,decision_revision_sha256,decision_assay_sha256)
         select lot_id,rev_num,$2,'BLOCK','FIXTURE','fixture',2,jcs_sha256,lab_pdf_sha256
         from public.lot_revisions where lot_id=$1 and rev_num=2 returning id",
    )
    .bind(lot)
    .bind(actor)
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "insert into public.chain_revocations(lot_id,rev_num,decision_id,reason_sha256)
         values($1,2,$2,$3)",
    )
    .bind(lot)
    .bind(decision)
    .bind(hex::encode(reason))
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("update public.lot_revisions set state='REVOKED' where lot_id=$1 and rev_num=2")
        .bind(lot)
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query("update public.lots set status='VOIDED' where id=$1")
        .bind(lot)
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(
        state(&pool, lot).await,
        ("VOIDED".into(), 2, "QUEUED".into(), None)
    );
    assert!(
        sqlx::query(
            "update public.lots set status='ANCHORED_EFFECTIVE',effective_revision=1 where id=$1"
        )
        .bind(lot)
        .execute(&pool)
        .await
        .is_err()
    );
    assert!(sqlx::query("update public.lot_revisions set state='ANCHORED_EFFECTIVE' where lot_id=$1 and rev_num=2")
        .bind(lot).execute(&pool).await.is_err());

    revocation::process(&pool, &provider, address, 2)
        .await
        .unwrap();
    let (_, _, s, first_hash) = state(&pool, lot).await;
    assert_eq!(s, "SUBMITTED");
    assert!(first_hash.is_some());
    make_due(&pool, lot).await;
    revocation::process(&pool, &provider, address, 2)
        .await
        .unwrap();
    assert_eq!(state(&pool, lot).await.2, "SUBMITTED", "depth requirement");
    // Simulate loss of worker tx-hash ACK. A canonical event then reconciles it.
    sqlx::query("update public.chain_revocations set status='QUEUED',tx_hash=null,sent_at=null where lot_id=$1")
        .bind(lot).execute(&pool).await.unwrap();
    let _: Value = provider.raw_request("evm_mine".into(), ()).await.unwrap();
    make_due(&pool, lot).await;
    revocation::process(&pool, &provider, address, 2)
        .await
        .unwrap();
    assert_eq!(
        state(&pool, lot).await,
        ("VOIDED".into(), 2, "CONFIRMED".into(), first_hash)
    );
    assert!(contract.voidLot(lot_hash, 2, reason).call().await.is_ok());
    assert!(
        contract
            .voidLot(lot_hash, 2, B256::from([4u8; 32]))
            .call()
            .await
            .is_err()
    );
    assert!(
        contract
            .anchorLot(lot_hash, 3, B256::from([5u8; 32]), B256::ZERO, 1)
            .call()
            .await
            .is_err()
    );

    let reverted: bool = provider
        .raw_request("evm_revert".into(), [snapshot])
        .await
        .unwrap();
    assert!(reverted);
    assert_eq!(
        contract
            .voidCommitments(lot_hash, 2)
            .call()
            .await
            .unwrap()
            .reasonHash,
        B256::ZERO
    );
    make_due(&pool, lot).await;
    revocation::process(&pool, &provider, address, 2)
        .await
        .unwrap();
    assert_eq!(
        state(&pool, lot).await,
        ("VOIDED".into(), 2, "QUEUED".into(), None)
    );
    make_due(&pool, lot).await;
    revocation::process(&pool, &provider, address, 2)
        .await
        .unwrap();
    assert_eq!(state(&pool, lot).await.2, "SUBMITTED");
    let _: Value = provider.raw_request("evm_mine".into(), ()).await.unwrap();
    make_due(&pool, lot).await;
    revocation::process(&pool, &provider, address, 2)
        .await
        .unwrap();
    assert_eq!(state(&pool, lot).await.2, "CONFIRMED");
    let history: Vec<String> = sqlx::query_scalar(
        "select state::text from public.lot_revisions where lot_id=$1 order by rev_num",
    )
    .bind(lot)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(history, ["SUPERSEDED", "REVOKED"]);
}
