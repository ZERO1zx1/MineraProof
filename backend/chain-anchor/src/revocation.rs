//! Durable, fail-closed relay of locally irreversible passport revocations.
use std::time::Duration;

use alloy::{
    primitives::{Address, B256, U256},
    providers::Provider,
    rpc::types::Filter,
    sol,
    sol_types::SolEvent,
};
use anyhow::{Context, Result, anyhow, ensure};
use mineraproof_trust_core::sha256;
use sqlx::{PgPool, Row};
use uuid::Uuid;

const MAX_ATTEMPTS: i32 = 8;

sol! {
    #[sol(rpc)]
    interface VoidAnchor {
        function voidLot(bytes32 lotIdHash, uint64 rev, bytes32 reasonHash) external;
        function voidCommitments(bytes32 lotIdHash, uint64 rev)
          external view returns (bytes32 reasonHash, uint256 blockNumber);
        event PassportVoided(bytes32 indexed lotIdHash, uint64 indexed rev,
                             bytes32 reasonHash, uint64 timestamp);
    }
}

struct Intent {
    lot: Uuid,
    revision: i32,
    reason: String,
    state: String,
    attempts: i32,
    tx: Option<String>,
    block: Option<i64>,
    block_hash: Option<String>,
    old_enough_to_retry: bool,
    chain_id: Option<i64>,
    address: Option<String>,
    lease: Uuid,
}

struct Proof {
    tx: String,
    block: i64,
    block_hash: String,
}

enum Outcome {
    Wait,
    Broadcast(String),
    Retry(&'static str),
    Review(&'static str),
    Canonical(Proof),
}

/// Process one due intent. Pending known transactions are not replaced. The
/// contract getter and exactly one canonical event recover a broadcast even
/// if the worker crashed before saving a transaction hash.
pub async fn process<P: Provider>(
    pool: &PgPool,
    provider: &P,
    address: Address,
    confirmations: u64,
) -> Result<()> {
    ensure!(confirmations > 0, "void finality requires confirmation");
    let Some(intent) = claim(pool).await? else {
        return Ok(());
    };
    let result = tokio::time::timeout(
        Duration::from_secs(60),
        inspect(pool, provider, address, confirmations, &intent),
    )
    .await;
    let outcome = match result {
        Ok(Ok(outcome)) => outcome,
        // Network errors are not evidence that a transaction was lost. Keep
        // known tx hashes, and keep the local passport void throughout.
        Ok(Err(error)) => {
            finish(pool, &intent, Outcome::Wait).await?;
            return Err(error);
        }
        Err(_) => {
            finish(pool, &intent, Outcome::Wait).await?;
            return Err(anyhow!("void RPC operation timed out"));
        }
    };
    finish(pool, &intent, outcome).await
}

async fn claim(pool: &PgPool) -> Result<Option<Intent>> {
    let lease = Uuid::new_v4();
    let row = sqlx::query(
        r#"with due as (
            select v.lot_id from public.chain_revocations v
            join public.lots l on l.id=v.lot_id
            where v.status in ('QUEUED','SUBMITTED','CONFIRMED')
              and not l.is_synthetic and l.status='VOIDED' and l.effective_revision=v.rev_num
              and v.next_check_at <= now()
              and (v.lease_expires_at is null or v.lease_expires_at <= now())
            order by v.next_check_at,v.created_at,v.lot_id
            for update of v skip locked limit 1
        ) update public.chain_revocations v
          set lease_token=$1,lease_expires_at=now()+interval '3 minutes'
          from due where v.lot_id=due.lot_id
          returning v.lot_id,v.rev_num,v.reason_sha256::text,v.status,v.attempts,
                    v.tx_hash,v.block_number,v.block_hash,
                    coalesce(v.sent_at < now()-interval '5 minutes', false) as old_enough,
                    v.chain_id,v.contract_address"#,
    )
    .bind(lease)
    .fetch_optional(pool)
    .await?;
    row.map(|r| {
        Ok(Intent {
            lot: r.try_get("lot_id")?,
            revision: r.try_get("rev_num")?,
            reason: r.try_get("reason_sha256")?,
            state: r.try_get("status")?,
            attempts: r.try_get("attempts")?,
            tx: r.try_get("tx_hash")?,
            block: r.try_get("block_number")?,
            block_hash: r.try_get("block_hash")?,
            old_enough_to_retry: r.try_get("old_enough")?,
            chain_id: r.try_get("chain_id")?,
            address: r.try_get("contract_address")?,
            lease,
        })
    })
    .transpose()
}

async fn inspect<P: Provider>(
    pool: &PgPool,
    provider: &P,
    address: Address,
    confirmations: u64,
    intent: &Intent,
) -> Result<Outcome> {
    let chain_id = i64::try_from(provider.get_chain_id().await?)?;
    let address_string = format!("{address:#x}");
    if let (Some(previous), Some(contract)) = (intent.chain_id, &intent.address) {
        if chain_id != previous || address_string != *contract {
            return Ok(Outcome::Review("CHAIN_CONFIG_CHANGED"));
        }
    } else {
        let changed = sqlx::query(
            "update public.chain_revocations set chain_id=$3,contract_address=$4 where lot_id=$1 and lease_token=$2",
        )
        .bind(intent.lot)
        .bind(intent.lease)
        .bind(chain_id)
        .bind(&address_string)
        .execute(pool)
        .await?;
        ensure!(changed.rows_affected() == 1, "void lease lost");
    }

    let contract = VoidAnchor::new(address, provider);
    let lot_hash = B256::from(sha256(intent.lot.as_bytes()));
    let revision = u64::try_from(intent.revision)?;
    let reason = format!("0x{}", intent.reason)
        .parse::<B256>()
        .context("invalid stored void reason commitment")?;

    // A contract without the expected getter cannot pass; an older deployment
    // may emit a log but has no immutable/readable revocation guarantee.
    let existing = contract.voidCommitments(lot_hash, revision).call().await?;
    if existing.reasonHash != B256::ZERO {
        if existing.reasonHash != reason {
            return Ok(Outcome::Review("CHAIN_REASON_CONFLICT"));
        }
        let first_seen = u64::try_from(existing.blockNumber)?;
        let height = provider.get_block_number().await?;
        if !depth_reached(height, first_seen, confirmations) {
            if intent.state == "CONFIRMED" {
                return Ok(Outcome::Retry("VOID_FINALITY_DEPTH_LOST"));
            }
            return Ok(Outcome::Wait);
        }
        return match canonical_proof(provider, address, first_seen, lot_hash, revision, reason)
            .await?
        {
            Some(proof) => Ok(Outcome::Canonical(proof)),
            None if intent.state == "CONFIRMED" => Ok(Outcome::Retry("VOID_CANONICAL_LOG_LOST")),
            None => Ok(Outcome::Wait),
        };
    }

    if intent.state == "CONFIRMED" {
        return Ok(Outcome::Retry("VOID_REORG_DETECTED"));
    }
    if let Some(hash) = &intent.tx {
        let hash = hash
            .parse::<B256>()
            .context("invalid stored void tx hash")?;
        if let Some(receipt) = provider.get_transaction_receipt(hash).await? {
            if receipt.status() {
                // A successful receipt by itself is not revocation evidence.
                if intent.old_enough_to_retry {
                    return Ok(Outcome::Retry("VOID_TX_MISSING_COMMITMENT"));
                }
                return Ok(Outcome::Wait);
            }
            return Ok(Outcome::Retry("VOID_TX_REVERTED"));
        }
        if !intent.old_enough_to_retry || provider.get_transaction_by_hash(hash).await?.is_some() {
            return Ok(Outcome::Wait);
        }
        return Ok(Outcome::Retry("VOID_TX_DROPPED"));
    }
    if intent.attempts >= MAX_ATTEMPTS {
        return Ok(Outcome::Review("VOID_RETRY_LIMIT"));
    }
    // Record attempts and delay before calling RPC. If this process dies
    // during broadcast, the next owner waits, then checks the contract first.
    let changed = sqlx::query(
        r#"update public.chain_revocations
           set attempts=attempts+1,next_check_at=now()+interval '2 minutes'
           where lot_id=$1 and lease_token=$2 and status='QUEUED'"#,
    )
    .bind(intent.lot)
    .bind(intent.lease)
    .execute(pool)
    .await?;
    ensure!(
        changed.rows_affected() == 1,
        "void lease lost before broadcast"
    );
    let pending = contract.voidLot(lot_hash, revision, reason).send().await?;
    Ok(Outcome::Broadcast(format!("{:#x}", pending.tx_hash())))
}

fn depth_reached(height: u64, included: u64, required: u64) -> bool {
    required > 0
        && height
            .checked_sub(included)
            .is_some_and(|d| d >= required - 1)
}

async fn canonical_proof<P: Provider>(
    provider: &P,
    address: Address,
    block: u64,
    lot_hash: B256,
    revision: u64,
    reason: B256,
) -> Result<Option<Proof>> {
    let filter = Filter::new()
        .address(address)
        .event_signature(VoidAnchor::PassportVoided::SIGNATURE_HASH)
        .topic1(lot_hash)
        .topic2(B256::from(U256::from(revision).to_be_bytes::<32>()))
        .from_block(block)
        .to_block(block);
    let logs = provider.get_logs(&filter).await?;
    let [log] = logs.as_slice() else {
        return Ok(None);
    };
    let decoded = log.log_decode_validate::<VoidAnchor::PassportVoided>()?;
    let event = &decoded.inner.data;
    if log.removed
        || log.address() != address
        || log.block_number != Some(block)
        || event.lotIdHash != lot_hash
        || event.rev != revision
        || event.reasonHash != reason
    {
        return Ok(None);
    }
    let (Some(tx), Some(block_hash)) = (log.transaction_hash, log.block_hash) else {
        return Ok(None);
    };
    let Some(receipt) = provider.get_transaction_receipt(tx).await? else {
        return Ok(None);
    };
    if !receipt.status()
        || receipt.block_hash != Some(block_hash)
        || receipt.block_number != Some(block)
        || receipt.transaction_hash != tx
    {
        return Ok(None);
    }
    if !provider
        .get_block_by_number(block.into())
        .await?
        .is_some_and(|canonical| canonical.header.hash == block_hash)
    {
        return Ok(None);
    }
    Ok(Some(Proof {
        tx: format!("{tx:#x}"),
        block: i64::try_from(block)?,
        block_hash: format!("{block_hash:#x}"),
    }))
}

async fn finish(pool: &PgPool, i: &Intent, outcome: Outcome) -> Result<()> {
    let mut tx = pool.begin().await?;
    let event = match outcome {
        Outcome::Wait => {
            let updated = sqlx::query(
                r#"update public.chain_revocations set lease_token=null,lease_expires_at=null,
                      next_check_at=greatest(next_check_at,now()+interval '45 seconds')
                   where lot_id=$1 and lease_token=$2"#,
            )
            .bind(i.lot)
            .bind(i.lease)
            .execute(&mut *tx)
            .await?;
            ensure!(
                updated.rows_affected() == 1,
                "void lease lost before next check"
            );
            None
        }
        Outcome::Broadcast(hash) => {
            let updated = sqlx::query(
                r#"update public.chain_revocations set status='SUBMITTED',tx_hash=$3,sent_at=now(),
                      block_number=null,block_hash=null,confirmed_at=null,last_error=null,
                      next_check_at=now()+interval '15 seconds',lease_token=null,lease_expires_at=null
                   where lot_id=$1 and lease_token=$2"#,
            )
            .bind(i.lot)
            .bind(i.lease)
            .bind(hash)
            .execute(&mut *tx)
            .await?;
            ensure!(
                updated.rows_affected() == 1,
                "void lease lost after broadcast"
            );
            Some(("VOID_ANCHOR_SUBMITTED", true))
        }
        Outcome::Canonical(proof) => {
            let notify = i.state != "CONFIRMED"
                || i.tx.as_ref() != Some(&proof.tx)
                || i.block != Some(proof.block)
                || i.block_hash.as_ref() != Some(&proof.block_hash);
            let updated = sqlx::query(
                r#"update public.chain_revocations set status='CONFIRMED',tx_hash=$3,
                      block_number=$4,block_hash=$5,confirmed_at=coalesce(confirmed_at,now()),
                      last_error=null,next_check_at=now()+interval '1 minute',
                      lease_token=null,lease_expires_at=null
                   where lot_id=$1 and lease_token=$2"#,
            )
            .bind(i.lot)
            .bind(i.lease)
            .bind(&proof.tx)
            .bind(proof.block)
            .bind(&proof.block_hash)
            .execute(&mut *tx)
            .await?;
            ensure!(
                updated.rows_affected() == 1,
                "void lease lost before finality"
            );
            notify.then_some(("VOID_ANCHOR_CONFIRMED", true))
        }
        Outcome::Retry(reason) | Outcome::Review(reason) => {
            let status = if matches!(outcome, Outcome::Review(_)) {
                "NEEDS_REVIEW"
            } else {
                "QUEUED"
            };
            let updated = sqlx::query(
                r#"update public.chain_revocations set status=$3,tx_hash=null,sent_at=null,
                      block_number=null,block_hash=null,confirmed_at=null,last_error=$4,
                      next_check_at=now()+interval '30 seconds',lease_token=null,lease_expires_at=null
                   where lot_id=$1 and lease_token=$2"#,
            )
            .bind(i.lot)
            .bind(i.lease)
            .bind(status)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
            ensure!(
                updated.rows_affected() == 1,
                "void lease lost during recovery"
            );
            Some((reason, false))
        }
    };
    if let Some((event, success)) = event {
        sqlx::query(
            "select public.append_audit_log('global',null,'SYSTEM',$1,$2,$3,'CHAIN_WORKER',$4::char(64),$5)",
        )
        .bind(event)
        .bind(i.lot)
        .bind(i.revision)
        .bind(&i.reason)
        .bind(success)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_explicit_canonical_depth() {
        assert!(depth_reached(100, 100, 1));
        assert!(depth_reached(103, 100, 4));
        assert!(!depth_reached(102, 100, 4));
        assert!(!depth_reached(99, 100, 1));
        assert!(!depth_reached(100, 100, 0));
    }
}
