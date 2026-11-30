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
};
use anyhow::{Context, Result, bail};
use mineraproof_trust_core::{canonicalize, sha256};
use serde_json::Value;
use sqlx::{
    PgPool, Row,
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
    recover_stale_claims(&pool).await?;
    let mut listener = PgListener::connect(&database_url).await?;
    listener.listen("anchor_queue").await?;
    let signer: PrivateKeySigner = private_key
        .parse()
        .context("invalid CHAIN_ANCHOR_PRIVATE_KEY")?;
    let wallet = EthereumWallet::from(signer);
    let provider = Arc::new(
        ProviderBuilder::new()
            .wallet(wallet)
            .connect(&rpc_url)
            .await?,
    );
    let contract = CarbonPassportAnchor::new(contract_address, provider);
    let mut last_audit_head: Option<(i64, String)> = None;
    let mut last_reorg_check = Instant::now() - Duration::from_secs(61);

    loop {
        if last_reorg_check.elapsed() >= Duration::from_secs(60) {
            if let Err(error) = monitor_finalized(&pool, contract.provider()).await {
                tracing::warn!(%error, "finalized anchor monitor failed; retaining current DB state");
            }
            last_reorg_check = Instant::now();
        }
        let batch = claim_batch(&pool).await?;
        if batch.is_empty() {
            let _ = tokio::time::timeout(Duration::from_secs(15), listener.recv()).await;
            continue;
        }
        for candidate in batch {
            let lot_hash = B256::from(sha256(candidate.lot_id.as_bytes()));
            let doc_hash = parse_hash(&candidate.jcs_hash)?;
            let geo_hash = B256::from(sha256(&canonicalize(&candidate.concession)?));
            let revision = u64::try_from(candidate.revision).context("negative revision")?;
            let submission = contract
                .anchorLot(lot_hash, revision, doc_hash, geo_hash, 1)
                .send()
                .await;
            let pending = match submission {
                Ok(value) => value,
                Err(error) => {
                    tracing::error!(lot_id=%candidate.lot_id, revision, %error, "anchor broadcast failed");
                    requeue(&pool, &candidate, "ANCHOR_BROADCAST_FAILED").await?;
                    continue;
                }
            };
            let tx_hash = *pending.tx_hash();
            mark_submitted(&pool, &candidate, &format!("{tx_hash:#x}")).await?;
            match tokio::time::timeout(
                Duration::from_secs(180),
                pending
                    .with_required_confirmations(confirmations)
                    .get_receipt(),
            )
            .await
            {
                Ok(Ok(receipt)) if receipt.status() => {
                    mark_final(
                        &pool,
                        &candidate,
                        &format!("{tx_hash:#x}"),
                        receipt.block_number,
                    )
                    .await?;
                    tracing::info!(lot_id=%candidate.lot_id, revision, %tx_hash, "anchor finalized");
                }
                Ok(Ok(_)) => {
                    requeue(&pool, &candidate, "ANCHOR_REVERTED").await?;
                }
                Ok(Err(error)) => {
                    tracing::warn!(lot_id=%candidate.lot_id, revision, %error, "receipt missing or reorged");
                    requeue(&pool, &candidate, "ANCHOR_RECEIPT_MISSING").await?;
                }
                Err(_) => {
                    requeue(&pool, &candidate, "ANCHOR_FINALITY_TIMEOUT").await?;
                }
            }
        }
        if let Some((seq, hash)) = latest_audit_head(&pool).await?
            && last_audit_head.as_ref() != Some(&(seq, hash.clone()))
        {
            let chain_id_hash = B256::from(sha256(b"global"));
            let curr_hash = parse_hash(&hash)?;
            let pending = contract
                .anchorAuditHead(
                    chain_id_hash,
                    u64::try_from(seq).context("negative audit sequence")?,
                    curr_hash,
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
            tracing::info!(seq, curr_hash=%hash, "audit head anchored");
            last_audit_head = Some((seq, hash));
        }
    }
}

async fn monitor_finalized<P>(pool: &PgPool, provider: &P) -> Result<()>
where
    P: Provider,
{
    let rows = sqlx::query(
        r#"select lot_id,rev_num,anchor_tx_hash,anchor_block
           from public.lot_revisions
           where state='ANCHORED_EFFECTIVE'
             and anchor_tx_hash is not null
             and anchor_block is not null
           order by created_at desc limit 256"#,
    )
    .fetch_all(pool)
    .await?;
    for row in rows {
        let lot_id: Uuid = row.try_get("lot_id")?;
        let revision: i32 = row.try_get("rev_num")?;
        let tx_hash: String = row.try_get("anchor_tx_hash")?;
        let anchor_block: i64 = row.try_get("anchor_block")?;
        let hash = B256::from_str(&tx_hash).context("invalid persisted anchor tx hash")?;
        let receipt = provider.get_transaction_receipt(hash).await?;
        let canonical = receipt.as_ref().is_some_and(|receipt| {
            receipt.status() && receipt.block_number == Some(anchor_block as u64)
        });
        if !canonical {
            rollback_reorg(pool, lot_id, revision, &tx_hash).await?;
        }
    }
    Ok(())
}

async fn rollback_reorg(pool: &PgPool, lot_id: Uuid, revision: i32, tx_hash: &str) -> Result<()> {
    let mut tx = pool.begin().await?;
    let changed = sqlx::query(
        r#"update public.lot_revisions
           set state='QUEUED_FOR_ANCHOR',anchor_tx_hash=null,anchor_block=null
           where lot_id=$1 and rev_num=$2 and state='ANCHORED_EFFECTIVE'"#,
    )
    .bind(lot_id)
    .bind(revision)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        tx.commit().await?;
        return Ok(());
    }
    let previous_effective: i32 = sqlx::query_scalar(
        r#"select coalesce(max(rev_num),0) from public.lot_revisions
           where lot_id=$1 and state='ANCHORED_EFFECTIVE' and rev_num < $2"#,
    )
    .bind(lot_id)
    .bind(revision)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "update public.lots set effective_revision=$2,status='QUEUED_FOR_ANCHOR' where id=$1",
    )
    .bind(lot_id)
    .bind(previous_effective)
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
    tracing::error!(%lot_id, revision, %tx_hash, previous_effective, "finalized anchor disappeared or changed block; requeued");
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
           where r.state='QUEUED_FOR_ANCHOR'
             and not exists (
               select 1 from public.lot_revisions p
               where p.lot_id=r.lot_id and p.rev_num<r.rev_num
                 and p.state not in ('ANCHORED_EFFECTIVE','SUPERSEDED','REVOKED')
             )
           order by r.created_at for update of r skip locked limit 64"#,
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

async fn recover_stale_claims(pool: &PgPool) -> Result<()> {
    let mut tx = pool.begin().await?;
    let rows: Vec<Uuid> = sqlx::query_scalar(
        r#"update public.lot_revisions set state='QUEUED_FOR_ANCHOR'
           where state='ANCHOR_SUBMITTED' and anchor_tx_hash is null returning lot_id"#,
    )
    .fetch_all(&mut *tx)
    .await?;
    for lot_id in rows {
        sqlx::query("update public.lots set status='QUEUED_FOR_ANCHOR' where id=$1")
            .bind(lot_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn mark_final(
    pool: &PgPool,
    candidate: &Candidate,
    tx_hash: &str,
    block_number: Option<u64>,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    let updated = sqlx::query(
        r#"update public.lot_revisions
           set state='ANCHORED_EFFECTIVE',anchor_tx_hash=$3,anchor_block=$4
           where lot_id=$1 and rev_num=$2 and state='ANCHOR_SUBMITTED'"#,
    )
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .bind(tx_hash)
    .bind(block_number.map(|value| value as i64))
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != 1 {
        bail!("revision state changed before finality commit");
    }
    sqlx::query(
        r#"update public.lots
           set effective_revision=$2,status='ANCHORED_EFFECTIVE'
           where id=$1 and latest_revision >= $2 and effective_revision <= $2"#,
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

async fn requeue(pool: &PgPool, candidate: &Candidate, event: &str) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"update public.lot_revisions set state='QUEUED_FOR_ANCHOR',anchor_tx_hash=null,anchor_block=null
           where lot_id=$1 and rev_num=$2 and state='ANCHOR_SUBMITTED'"#,
    )
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update public.lots set status='QUEUED_FOR_ANCHOR' where id=$1")
        .bind(candidate.lot_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "select public.append_audit_log('global',null,'SYSTEM',$1,$2,$3,'CHAIN_WORKER',$4::char(64),false)",
    )
    .bind(event)
    .bind(candidate.lot_id)
    .bind(candidate.revision)
    .bind(&candidate.jcs_hash)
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
