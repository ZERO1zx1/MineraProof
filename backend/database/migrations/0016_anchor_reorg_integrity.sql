begin;

alter table public.lot_revisions
  add column anchor_block_hash text check (anchor_block_hash ~ '^0x[0-9a-f]{64}$'),
  add column anchor_invalidated_at timestamptz;

create or replace function public.guard_revision_mutation()
returns trigger language plpgsql set search_path = '' as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'lot_revisions is strictly append-only' using errcode = '55000';
  end if;
  if (pg_catalog.to_jsonb(new) - array[
       'state','anchor_tx_hash','anchor_block','anchor_block_hash','anchor_invalidated_at']::text[])
     is distinct from
     (pg_catalog.to_jsonb(old) - array[
       'state','anchor_tx_hash','anchor_block','anchor_block_hash','anchor_invalidated_at']::text[]) then
    raise exception 'signed revision fields are immutable' using errcode = '55000';
  end if;
  if not (
    new.state = old.state
    or (old.state = 'QUEUED_FOR_ANCHOR' and new.state = 'ANCHOR_SUBMITTED')
    or (old.state = 'ANCHOR_SUBMITTED' and new.state in ('QUEUED_FOR_ANCHOR','ANCHORED_EFFECTIVE'))
    or (old.state = 'ANCHORED_EFFECTIVE' and new.state = 'REVOKED')
    or (old.state = 'ANCHORED_EFFECTIVE' and new.state = 'QUEUED_FOR_ANCHOR'
        and new.anchor_invalidated_at is not null
        and new.anchor_invalidated_at is distinct from old.anchor_invalidated_at)
  ) then
    raise exception 'invalid revision finality transition % -> %', old.state, new.state
      using errcode = '23514';
  end if;
  if new.state = 'QUEUED_FOR_ANCHOR'
     and (new.anchor_tx_hash is not null or new.anchor_block is not null or new.anchor_block_hash is not null) then
    raise exception 'queued revision cannot retain anchor metadata' using errcode = '23514';
  end if;
  if new.state = 'ANCHORED_EFFECTIVE'
     and (new.anchor_tx_hash is null or new.anchor_block is null) then
    raise exception 'effective revision requires transaction and block' using errcode = '23514';
  end if;
  return new;
end;
$$;
-- The buyer signed one precise effective revision. Do not leave an old
-- approval looking current after a patch, rollback, hold, or revocation.
create function public.reset_stale_export_clearance()
returns trigger language plpgsql set search_path = '' as $$
begin
  if new.latest_revision is distinct from old.latest_revision
     or new.effective_revision is distinct from old.effective_revision
     or (new.status is distinct from old.status and new.status in ('DISPUTED','VOIDED')) then
    update public.contract_milestones set status='PENDING',
      completed_at_utc=null,evidence_sig_hash=null
    where lot_id=new.id and milestone_code='EXPORT_GATE_CLEARED' and status='COMPLETED';
  end if;
  return new;
end;
$$;
create trigger reset_stale_export_clearance_after_lot_change
after update of latest_revision, effective_revision, status on public.lots
for each row execute function public.reset_stale_export_clearance();
revoke all on function public.reset_stale_export_clearance() from public;
commit;
