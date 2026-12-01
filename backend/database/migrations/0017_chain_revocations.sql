begin;

-- One durable intent per lot. Requester writes this atomically with the signed
-- BLOCK decision and local revocation; the worker updates only delivery fields.
create table public.chain_revocations (
  lot_id uuid primary key,
  rev_num integer not null check (rev_num >= 0),
  decision_id uuid not null unique references public.export_decisions(id) on delete restrict,
  reason_sha256 char(64) not null check (reason_sha256 ~ '^[0-9a-f]{64}$' and reason_sha256 <> repeat('0',64)),
  status text not null default 'QUEUED' check (status in ('QUEUED','SUBMITTED','CONFIRMED','NEEDS_REVIEW','LOCAL_ONLY')),
  attempts integer not null default 0 check (attempts >= 0),
  next_check_at timestamptz not null default now(),
  lease_token uuid,
  lease_expires_at timestamptz,
  tx_hash text check (tx_hash ~ '^0x[0-9a-f]{64}$'),
  chain_id bigint check (chain_id > 0),
  contract_address text check (contract_address ~ '^0x[0-9a-f]{40}$'),
  block_number bigint check (block_number >= 0),
  block_hash text check (block_hash ~ '^0x[0-9a-f]{64}$'),
  sent_at timestamptz,
  last_error text,
  created_at timestamptz not null default now(),
  confirmed_at timestamptz,
  foreign key (lot_id, rev_num) references public.lot_revisions(lot_id, rev_num) on delete restrict,
  check ((lease_token is null) = (lease_expires_at is null)),
  check ((chain_id is null) = (contract_address is null)),
  check (status <> 'SUBMITTED' or (tx_hash is not null and sent_at is not null)),
  check (status <> 'CONFIRMED' or
    (tx_hash is not null and block_number is not null and block_hash is not null
       and confirmed_at is not null and chain_id is not null))
);
create index chain_revocations_work_idx on public.chain_revocations(next_check_at, created_at)
  where status in ('QUEUED','SUBMITTED','CONFIRMED');
alter table public.chain_revocations enable row level security;
revoke all on public.chain_revocations from public, anon, authenticated;

create function public.guard_chain_revocation_intent()
returns trigger language plpgsql
set search_path = '' as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'revocation intent cannot be deleted' using errcode = '55000';
  elsif tg_op = 'UPDATE' then
    if old.status = 'LOCAL_ONLY' and new.status <> 'LOCAL_ONLY' then
      raise exception 'synthetic revocation cannot be broadcast' using errcode = '23514';
    end if;
    if (new.lot_id,new.rev_num,new.decision_id,new.reason_sha256,new.created_at)
       is distinct from (old.lot_id,old.rev_num,old.decision_id,old.reason_sha256,old.created_at)
       or (old.chain_id is not null and (new.chain_id,new.contract_address)
                                           is distinct from (old.chain_id,old.contract_address)) then
      raise exception 'revocation intent identity is immutable' using errcode = '55000';
    end if;
  elsif not exists (
    select 1 from public.export_decisions d
      join public.lots l on l.id = d.lot_id
      join public.lot_revisions r on r.lot_id = d.lot_id and r.rev_num = d.rev_num
      join public.lot_contracts c on c.lot_id = l.id and c.status = 'ACTIVE'
      join public.users actor on actor.id = d.buyer_user_id and actor.org_id = c.buyer_org_id
      where d.id = new.decision_id and d.decision = 'BLOCK' and d.signature_version = 2
        and d.decision_revision_sha256 = r.jcs_sha256 and d.decision_assay_sha256 = r.lab_pdf_sha256
        and d.lot_id = new.lot_id and d.rev_num = new.rev_num
        and l.latest_revision = d.rev_num and l.effective_revision = d.rev_num
        and l.status in ('ANCHORED_EFFECTIVE','DISPUTED') and r.state = 'ANCHORED_EFFECTIVE'
  ) then
    raise exception 'revocation requires a BLOCK decision on the latest effective revision'
      using errcode = '23514';
  end if;
  if tg_op = 'INSERT' then
    if exists(select 1 from public.lots l where l.id = new.lot_id and l.is_synthetic) then
      new.status := 'LOCAL_ONLY';
    else
      new.status := 'QUEUED';
    end if;
  end if;
  return new;
end;
$$;
create trigger guard_chain_revocation_intent
  before insert or update or delete on public.chain_revocations
  for each row execute function public.guard_chain_revocation_intent();
create trigger chain_revocations_no_truncate before truncate on public.chain_revocations
  for each statement execute function public.reject_immutable_mutation();

-- 0016 owns the broader anchor finality transition table. The extra guard
-- here ties entry to REVOKED to the recorded reason and makes it terminal.
create function public.guard_revision_revocation_intent()
returns trigger language plpgsql
set search_path = '' as $$
begin
  if old.state = 'REVOKED' and new.state <> 'REVOKED' then
    raise exception 'revoked revision cannot return to service' using errcode = '23514';
  end if;
  if new.state = 'REVOKED' and old.state <> 'REVOKED' and not exists (
    select 1 from public.chain_revocations v where v.lot_id = old.lot_id and v.rev_num = old.rev_num
  ) then
    raise exception 'revoked revision requires a durable intent' using errcode = '23514';
  end if;
  return new;
end;
$$;
create trigger guard_revision_revocation_intent
  before update on public.lot_revisions
  for each row execute function public.guard_revision_revocation_intent();

create function public.guard_voided_lot()
returns trigger language plpgsql
set search_path = '' as $$
begin
  if (new.status is distinct from old.status or new.effective_revision is distinct from old.effective_revision
      or new.latest_revision is distinct from old.latest_revision
      or new.is_synthetic is distinct from old.is_synthetic)
     and exists (select 1 from public.chain_revocations v where v.lot_id = old.id)
     and (new.status <> 'VOIDED' or new.effective_revision <> old.effective_revision
         or new.latest_revision <> old.latest_revision
         or new.is_synthetic <> old.is_synthetic) then
    raise exception 'voided lot cannot reactivate or fall back to an old revision' using errcode = '23514';
  end if;
  return new;
end;
$$;
create trigger guard_voided_lot before update on public.lots
  for each row execute function public.guard_voided_lot();

-- Deferred guarantee: an intent must never commit while the local passport
-- can still validate. Workers do not re-enter this trigger on status updates.
create function public.assert_revocation_fail_closed()
returns trigger language plpgsql
set search_path = '' as $$
begin
  if not exists (
    select 1 from public.lots l join public.lot_revisions r
      on r.lot_id=l.id and r.rev_num=l.effective_revision
    where l.id=new.lot_id and l.effective_revision=new.rev_num
      and l.status='VOIDED' and r.state='REVOKED'
  ) then
    raise exception 'revocation must atomically disable the local passport' using errcode = '23514';
  end if;
  if new.status = 'QUEUED' then
    perform pg_catalog.pg_notify('anchor_void_queue',new.lot_id::text || ':' || new.rev_num::text);
  end if;
  return null;
end;
$$;
create constraint trigger assert_revocation_fail_closed
  after insert on public.chain_revocations deferrable initially deferred
  for each row execute function public.assert_revocation_fail_closed();

revoke all on function public.guard_chain_revocation_intent() from public;
revoke all on function public.guard_revision_revocation_intent() from public;
revoke all on function public.guard_voided_lot() from public;
revoke all on function public.assert_revocation_fail_closed() from public;
commit;
