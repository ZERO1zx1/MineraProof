use std::{
    env,
    str::FromStr,
    sync::Arc,
    time::{Duration, Instant},
};

use alloy::{
    network::EthereumWallet,
    primitives::{Address, B256},
    providers::{Provider, ProviderBuilder},
    signers::local::PrivateKeySigner,
    sol,
    sol_types::SolEvent,
};
use anyhow::{Context, Result, bail};
use mineraproof_chain_anchor::revocation;
use mineraproof_trust_core::{canonicalize, sha256};
use serde_json::Value;
use sqlx::{
    Connection, PgConnection, PgPool, Row,
    postgres::{PgListener, PgPoolOptions},
};
use uuid::Uuid;

sol! {
    #[sol(rpc)]
    interface CarbonPassportAnchor {
        function anchorLot(
            bytes32 lotIdHash,
            uint64 rev,
            bytes32 docHash,
            bytes32 geoHash,
            uint8 status
        ) external;
        event PassportAnchored(bytes32 indexed lotIdHash, uint64 indexed rev, bytes32 indexed docHash, bytes32 geoHash, uint8 status, uint64 timestamp);
        function anchorAuditHead(bytes32 chainIdHash, uint64 seq, bytes32 currHash) external;
    }
}

#[derive(Debug)]
struct Candidate {
    lot_id: Uuid,
    revision: i32,
    jcs_hash: String,
    concession: Value,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let database_url = required("DATABASE_DIRECT_URL")?;
    let rpc_url = required("CHAIN_RPC_URL")?;
    let private_key = required("CHAIN_ANCHOR_PRIVATE_KEY")?;
    let contract_address = Address::from_str(&required("CHAIN_ANCHOR_CONTRACT_ADDRESS")?)
        .context("invalid CHAIN_ANCHOR_CONTRACT_ADDRESS")?;
    let confirmations: u64 = env::var("CHAIN_CONFIRMATIONS")
        .unwrap_or_else(|_| "4".to_owned())
        .parse()
        .context("CHAIN_CONFIRMATIONS must be an integer")?;
    if confirmations == 0 {
        bail!("CHAIN_CONFIRMATIONS must be at least 1");
    }
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&database_url)
        .await?;

    let mut listener = PgListener::connect(&database_url).await?;
    listener.listen("anchor_queue").await?;
    listener.listen("anchor_void_queue").await?;
    let signer: PrivateKeySigner = private_key
        .parse()
        .context("invalid CHAIN_ANCHOR_PRIVATE_KEY")?;
    let wallet = EthereumWallet::from(signer);
    let provider = Arc::new(
        ProviderBuilder::new()
            .disable_recommended_fillers()
            .with_gas_estimation()
            .with_simple_nonce_management()
            .fetch_chain_id()
            .wallet(wallet)
            .connect(&rpc_url)
            .await?,
    );
    if provider.get_code_at(contract_address).await?.is_empty() {
        bail!("configured anchor address has no deployed contract");
    }
    let chain_id = provider.get_chain_id().await?;
    let expected_chain_id: u64 = required("CHAIN_EXPECTED_CHAIN_ID")?
        .parse()
        .context("CHAIN_EXPECTED_CHAIN_ID must be an integer")?;
    if chain_id != expected_chain_id {
        bail!("RPC chain ID differs from CHAIN_EXPECTED_CHAIN_ID");
    }
    // Keep this dedicated connection for the process lifetime. Never let two
    // workers contend for one relayer or automatically replace ambiguous sends.
    let mut worker_lock = PgConnection::connect(&database_url).await?;
    if !sqlx::query_scalar::<_, bool>("select pg_try_advisory_lock(5169857327182580507)")
        .fetch_one(&mut worker_lock)
        .await?
    {
        bail!("another anchor worker is already active");
    }
    let contract = CarbonPassportAnchor::new(contract_address, provider);
    let mut last_audit_head: Option<(i64, String)> = None;
    let mut reorg_cursor: Option<(Uuid, i32)> = None;
    let mut last_reorg_check = Instant::now() - Duration::from_secs(61);

    loop {
        if last_reorg_check.elapsed() >= Duration::from_secs(60) {
            if let Err(error) =
                monitor_finalized(&pool, contract.provider(), &mut reorg_cursor).await
            {
                tracing::warn!(%error, "finalized anchor monitor failed; retaining current DB state");
            }
            last_reorg_check = Instant::now();
        }
        sqlx::query("select 1").execute(&mut worker_lock).await?;
        if let Err(error) =
            reconcile_submitted(&pool, contract.provider(), contract_address, confirmations).await
        {
            tracing::warn!(%error, "submitted anchor reconciliation failed; keeping pending state");
        }
        if let Err(error) =
            revocation::process(&pool, contract.provider(), contract_address, confirmations).await
        {
            tracing::warn!(%error, "void queue processing failed");
        }
        let batch = claim_batch(&pool).await?;
        for candidate in &batch {
            let lot_hash = B256::from(sha256(candidate.lot_id.as_bytes()));
            let doc_hash = parse_hash(&candidate.jcs_hash)?;
            let geo_hash = B256::from(sha256(&canonicalize(&candidate.concession)?));
            let revision = u64::try_from(candidate.revision).context("negative revision")?;
            match contract
                .anchorLot(lot_hash, revision, doc_hash, geo_hash, 1)
                .send()
                .await
            {
                Ok(pending) => {
                    mark_submitted(&pool, candidate, &format!("{:#x}", pending.tx_hash())).await?
                }
                Err(_) => {
                    tracing::error!(lot_id=%candidate.lot_id, revision, "anchor send uncertain; reconcile before requeueing");
                }
            }
        }
        if batch.is_empty() {
            let _ = tokio::time::timeout(Duration::from_secs(15), listener.recv()).await;
        }
        if !batch.is_empty() {
            let audit = async {
                if let Some((seq, hash)) = latest_audit_head(&pool).await?
                    && last_audit_head.as_ref() != Some(&(seq, hash.clone()))
                {
                    let pending = contract
                        .anchorAuditHead(
                            B256::from(sha256(b"global")),
                            u64::try_from(seq).context("negative audit sequence")?,
                            parse_hash(&hash)?,
                        )
                        .send()
                        .await?;
                    let receipt = pending
                        .with_required_confirmations(confirmations)
                        .get_receipt()
                        .await?;
                    if !receipt.status() {
                        bail!("audit-head anchor transaction reverted");
                    }
                    last_audit_head = Some((seq, hash));
                }
                Ok::<(), anyhow::Error>(())
            };
            if !matches!(
                tokio::time::timeout(Duration::from_secs(60), audit).await,
                Ok(Ok(()))
            ) {
                tracing::warn!("audit-head anchoring did not finish");
            }
        }
    }
}

async fn reconcile_submitted<P: Provider>(
    pool: &PgPool,
    provider: &P,
    address: Address,
    confirmations: u64,
) -> Result<()> {
    let rows = sqlx::query(
        r#"select r.lot_id,r.rev_num,r.jcs_sha256::text,l.concession_geojson,r.anchor_tx_hash
           from public.lot_revisions r join public.lots l on l.id=r.lot_id
           where r.state='ANCHOR_SUBMITTED' and r.anchor_tx_hash is not null and not l.is_synthetic
           order by r.created_at, r.lot_id"#,
    )
    .fetch_all(pool)
    .await?;
    if rows.is_empty() {
        return Ok(());
    }
    let latest = provider.get_block_number().await?;
    for row in rows {
        let candidate = Candidate {
            lot_id: row.try_get("lot_id")?,
            revision: row.try_get("rev_num")?,
            jcs_hash: row.try_get("jcs_sha256")?,
            concession: row.try_get("concession_geojson")?,
        };
        let tx_hash: String = row.try_get("anchor_tx_hash")?;
        let Some(receipt) = provider
            .get_transaction_receipt(B256::from_str(&tx_hash)?)
            .await?
        else {
            continue;
        };
        let Some(block) = receipt.block_number else {
            continue;
        };
        if latest
            .checked_sub(block)
            .is_none_or(|age| age < confirmations - 1)
        {
            continue;
        }
        if !receipt.status() {
            // A mined revert is not a transport failure; do not retry an
            // unknown reason (e.g., the contract already has a commitment).
            tracing::error!(lot_id=%candidate.lot_id, revision=candidate.revision, "anchor transaction reverted; operator reconciliation required");
            continue;
        }
        let block_hash = receipt.block_hash.context("receipt lacks block hash")?;
        let doc_hash = parse_hash(&candidate.jcs_hash)?;
        let lot_hash = B256::from(sha256(candidate.lot_id.as_bytes()));
        let geo_hash = B256::from(sha256(&canonicalize(&candidate.concession)?));
        let revision = u64::try_from(candidate.revision)?;
        if !receipt.inner.logs().iter().any(|log| {
            log.address() == address
                && CarbonPassportAnchor::PassportAnchored::decode_log(&log.inner).is_ok_and(
                    |event| {
                        event.data.lotIdHash == lot_hash
                            && event.data.rev == revision
                            && event.data.docHash == doc_hash
                            && event.data.geoHash == geo_hash
                            && event.data.status == 1
                    },
                )
        }) {
            tracing::error!(lot_id=%candidate.lot_id, revision, "receipt lacks matching passport event; not finalized");
            continue;
        }
        mark_final(pool, &candidate, &tx_hash, Some(block), Some(block_hash)).await?;
    }
    Ok(())
}

async fn monitor_finalized<P>(
    pool: &PgPool,
    provider: &P,
    cursor: &mut Option<(Uuid, i32)>,
) -> Result<()>
where
    P: Provider,
{
    let rows = sqlx::query(
        r#"select lot_id,rev_num,anchor_tx_hash,anchor_block,anchor_block_hash
           from public.lot_revisions r
           where state='ANCHORED_EFFECTIVE'
             and exists (select 1 from public.lots l where l.id=r.lot_id and not l.is_synthetic)
             and anchor_tx_hash is not null and anchor_block is not null
             and ($1::uuid is null or (lot_id,rev_num)>($1,$2))
           order by lot_id,rev_num limit 128"#,
    )
    .bind(cursor.map(|entry| entry.0))
    .bind(cursor.map(|entry| entry.1))
    .fetch_all(pool)
    .await?;
    if rows.is_empty() {
        *cursor = None;
    }
    for row in rows {
        let lot_id: Uuid = row.try_get("lot_id")?;
        let revision: i32 = row.try_get("rev_num")?;
        let tx_hash: String = row.try_get("anchor_tx_hash")?;
        let anchor_block: i64 = row.try_get("anchor_block")?;
        let stored_hash: Option<String> = row.try_get("anchor_block_hash")?;
        let hash = B256::from_str(&tx_hash).context("invalid persisted anchor tx hash")?;
        let receipt = provider.get_transaction_receipt(hash).await?;
        let observed = receipt.as_ref().and_then(|receipt| {
            (receipt.status() && receipt.block_number == u64::try_from(anchor_block).ok())
                .then_some(receipt.block_hash)
                .flatten()
                .map(|hash| format!("{hash:#x}"))
        });
        match (observed, stored_hash) {
            (Some(observed), Some(stored)) if observed == stored => {}
            (Some(observed), None) => {
                sqlx::query(
                    "update public.lot_revisions set anchor_block_hash=$4 where lot_id=$1 and rev_num=$2 and anchor_tx_hash=$3 and state='ANCHORED_EFFECTIVE' and anchor_block_hash is null",
                ).bind(lot_id).bind(revision).bind(&tx_hash).bind(observed).execute(pool).await?;
            }
            _ => {
                rollback_reorg(pool, lot_id, revision, &tx_hash, anchor_block).await?;
            }
        }
        *cursor = Some((lot_id, revision));
    }
    Ok(())
}

async fn lock_lot(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, lot_id: Uuid) -> Result<()> {
    sqlx::query("select id from public.lots where id=$1 for update")
        .bind(lot_id)
        .fetch_one(&mut **tx)
        .await?;
    Ok(())
}

async fn rollback_reorg(
    pool: &PgPool,
    lot_id: Uuid,
    revision: i32,
    tx_hash: &str,
    block: i64,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    lock_lot(&mut tx, lot_id).await?;
    let changed = sqlx::query(
        r#"update public.lot_revisions
           set state='QUEUED_FOR_ANCHOR',anchor_tx_hash=null,anchor_block=null,
               anchor_block_hash=null,anchor_invalidated_at=clock_timestamp()
           where lot_id=$1 and rev_num=$2 and state='ANCHORED_EFFECTIVE'
             and anchor_tx_hash=$3 and anchor_block=$4"#,
    )
    .bind(lot_id)
    .bind(revision)
    .bind(tx_hash)
    .bind(block)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Ok(());
    }
    // Do not make an earlier document valid again. Reverify in revision order.
    sqlx::query(
        r#"update public.lots set effective_revision=0,
              status=case when status in ('VOIDED','DISPUTED') then status
                          else 'QUEUED_FOR_ANCHOR'::public.lot_status end
           where id=$1 and effective_revision=$2"#,
    )
    .bind(lot_id)
    .bind(revision)
    .execute(&mut *tx)
    .await?;
    let payload_hash = hex::encode(sha256(tx_hash.as_bytes()));
    sqlx::query(
        "select public.append_audit_log('global',null,'SYSTEM','ANCHOR_REORG_DETECTED',$1,$2,'CHAIN_WORKER',$3::char(64),false)",
    )
    .bind(lot_id)
    .bind(revision)
    .bind(payload_hash)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::error!(%lot_id, revision, "finalized anchor disappeared or changed block; requeued");
    Ok(())
}

async fn latest_audit_head(pool: &PgPool) -> Result<Option<(i64, String)>> {
    sqlx::query_as::<_, (i64, String)>(
        r#"select seq,curr_hash::text from public.audit_logs
           where chain_id='global' order by seq desc limit 1"#,
    )
    .fetch_optional(pool)
    .await
    .map_err(Into::into)
}

async fn claim_batch(pool: &PgPool) -> Result<Vec<Candidate>> {
    let mut tx = pool.begin().await?;
    let rows = sqlx::query(
        r#"select r.lot_id,r.rev_num,r.jcs_sha256::text,l.concession_geojson
           from public.lot_revisions r join public.lots l on l.id=r.lot_id
           where r.state='QUEUED_FOR_ANCHOR' and not l.is_synthetic and l.status not in ('VOIDED','DISPUTED')
             and not exists (
               select 1 from public.lot_revisions p
               where p.lot_id=r.lot_id and p.rev_num<r.rev_num
                 and p.state not in ('ANCHORED_EFFECTIVE','SUPERSEDED','REVOKED')
             )
           order by r.created_at, r.lot_id for update of l skip locked limit 1"#,
    )
    .fetch_all(&mut *tx)
    .await?;
    let candidates: Vec<Candidate> = rows
        .into_iter()
        .map(|row| {
            Ok(Candidate {
                lot_id: row.try_get("lot_id")?,
                revision: row.try_get("rev_num")?,
                jcs_hash: row.try_get("jcs_sha256")?,
                concession: row.try_get("concession_geojson")?,
            })
        })
        .collect::<Result<_>>()?;
    for candidate in &candidates {
        sqlx::query(
            r#"update public.lot_revisions set state='ANCHOR_SUBMITTED'
               where lot_id=$1 and rev_num=$2 and state='QUEUED_FOR_ANCHOR'"#,
        )
        .bind(candidate.lot_id)
        .bind(candidate.revision)
        .execute(&mut *tx)
        .await?;
        sqlx::query("update public.lots set status='ANCHOR_SUBMITTED' where id=$1")
            .bind(candidate.lot_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(candidates)
}

async fn mark_submitted(pool: &PgPool, candidate: &Candidate, tx_hash: &str) -> Result<()> {
    let updated = sqlx::query(
        r#"update public.lot_revisions set anchor_tx_hash=$3
           where lot_id=$1 and rev_num=$2 and state='ANCHOR_SUBMITTED' and anchor_tx_hash is null"#,
    )
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .bind(tx_hash)
    .execute(pool)
    .await?;
    if updated.rows_affected() != 1 {
        bail!("anchor claim was lost before tx hash persistence");
    }
    Ok(())
}

async fn mark_final(
    pool: &PgPool,
    candidate: &Candidate,
    tx_hash: &str,
    block_number: Option<u64>,
    block_hash: Option<B256>,
) -> Result<()> {
    let block_number = i64::try_from(block_number.context("receipt lacks block number")?)?;
    let block_hash = format!("{:#x}", block_hash.context("receipt lacks block hash")?);
    let mut tx = pool.begin().await?;
    lock_lot(&mut tx, candidate.lot_id).await?;
    let updated = sqlx::query(
        r#"update public.lot_revisions
           set state='ANCHORED_EFFECTIVE',anchor_block=$4,anchor_block_hash=$5,anchor_invalidated_at=null
           where lot_id=$1 and rev_num=$2 and anchor_tx_hash=$3 and state='ANCHOR_SUBMITTED'"#,
    )
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .bind(tx_hash)
    .bind(block_number)
    .bind(block_hash)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != 1 {
        bail!("revision state changed before finality commit");
    }
    sqlx::query(
        r#"update public.lots
           set effective_revision=$2,status='ANCHORED_EFFECTIVE'
           where id=$1 and latest_revision >= $2 and effective_revision <= $2
             and status not in ('DISPUTED','VOIDED')
             and not exists (
               select 1 from public.lot_revisions p
               where p.lot_id=$1 and p.rev_num>$2 and p.anchor_invalidated_at is not null
             )"#,
    )
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .execute(&mut *tx)
    .await?;
    let payload_hash = candidate.jcs_hash.clone();
    sqlx::query(
        "select public.append_audit_log('global',null,'SYSTEM','ANCHOR_FINALIZED',$1,$2,'CHAIN_WORKER',$3::char(64),true)",
    )
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .bind(payload_hash)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

fn parse_hash(value: &str) -> Result<B256> {
    let bytes = hex::decode(value).context("invalid document hash")?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("document hash must be 32 bytes"))?;
    Ok(B256::from(bytes))
}

fn required(name: &str) -> Result<String> {
    env::var(name).with_context(|| format!("{name} is required"))
}

#[cfg(test)]
mod database_tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    #[ignore = "requires MINERAPROOF_GPS_TEST_DATABASE_URL (disposable DB)"]
    async fn reorg_never_reactivates_old_revision_and_detects_stale_receipts() -> Result<()> {
        let pool = PgPool::connect(&env::var("MINERAPROOF_GPS_TEST_DATABASE_URL")?).await?;
        let db: String = sqlx::query_scalar("select current_database()")
            .fetch_one(&pool)
            .await?;
        assert_eq!(db, "mineraproof_gps_test");
        sqlx::migrate!("../database/migrations").run(&pool).await?;

        let lot = Uuid::new_v4();
        let org = Uuid::new_v4();
        sqlx::query("insert into public.organizations(id,did,name,org_type,active_pubkey_ed25519) values ($1,$2,'Synthetic','MINE',$3)")
            .bind(org).bind(format!("did:web:demo.invalid:{org}")).bind("0".repeat(64)).execute(&pool).await?;
        sqlx::query("insert into public.lots(id,org_id,lot_code,mv_license,concession_geojson,curr_hash,is_synthetic,status,latest_revision,effective_revision) values ($1,$2,'MN-CU-2026-9217','MV-12111',$3,$4,true,'ANCHORED_EFFECTIVE',2,2)")
            .bind(lot).bind(org).bind(json!({})).bind("7".repeat(64)).execute(&pool).await?;
        sqlx::query("insert into public.lot_contracts(id,lot_id,contract_ref_code,seller_org_id,buyer_org_id,terms_enc,terms_jcs_sha256,seller_sig,status) values ($1,$1,'TEST-REORG-9217',$2,$2,'x',$3,'sig','ACTIVE')")
            .bind(lot).bind(org).bind("1".repeat(64)).execute(&pool).await?;
        sqlx::query("insert into public.contract_milestones(contract_id,lot_id,assigned_role,milestone_code,status,completed_at_utc,evidence_sig_hash) values ($1,$1,'CUSTOMS_BUYER','EXPORT_GATE_CLEARED','COMPLETED',now(),$2)")
            .bind(lot).bind("2".repeat(64)).execute(&pool).await?;
        for rev in [1, 2] {
            sqlx::query(r#"insert into public.lot_revisions
              (lot_id,rev_num,prev_jcs_hash,jcs_sha256,net_weight_t,wrapped_dek,kek_version,nonce_12b,
               ciphertext_uri,mine_sig,state,anchor_tx_hash,anchor_block,anchor_block_hash)
              values ($1,$2,$3,$4,'22.3500','x',1,$5,'private-file-uri','signature',
                      'ANCHORED_EFFECTIVE',$6,12,$7)"#)
                .bind(lot).bind(rev).bind("3".repeat(64)).bind(format!("{rev:064x}"))
                .bind(vec![0u8;12]).bind(format!("0x{rev:064x}")).bind(format!("0x{:064x}", 88))
                .execute(&pool).await?;
        }
        let effective = || {
            sqlx::query_scalar::<_, i32>("select effective_revision from public.lots where id=$1")
                .bind(lot)
                .fetch_one(&pool)
        };
        rollback_reorg(&pool, lot, 2, &format!("0x{:064x}", 7), 12).await?;
        assert_eq!(effective().await?, 2);
        rollback_reorg(&pool, lot, 2, &format!("0x{:064x}", 2), 12).await?;
        assert_eq!(effective().await?, 0);
        let clearance: String = sqlx::query_scalar(
            "select status from public.contract_milestones where lot_id=$1 and milestone_code='EXPORT_GATE_CLEARED'",
        ).bind(lot).fetch_one(&pool).await?;
        assert_eq!(clearance, "PENDING");

        rollback_reorg(&pool, lot, 1, &format!("0x{:064x}", 1), 12).await?;
        for revision in [1, 2] {
            let hash = format!("0x{:064x}", 100 + revision);
            sqlx::query("update public.lot_revisions set state='ANCHOR_SUBMITTED',anchor_tx_hash=$3 where lot_id=$1 and rev_num=$2")
                .bind(lot).bind(revision).bind(&hash).execute(&pool).await?;
            mark_final(
                &pool,
                &Candidate {
                    lot_id: lot,
                    revision,
                    jcs_hash: format!("{revision:064x}"),
                    concession: json!({}),
                },
                &hash,
                Some(17),
                Some(B256::repeat_byte(1)),
            )
            .await?;
            assert_eq!(effective().await?, if revision == 1 { 0 } else { 2 });
        }
        Ok(())
    }
}
