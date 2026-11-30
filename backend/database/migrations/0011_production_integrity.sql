begin;

alter table public.refresh_tokens
  add column family_id uuid not null default gen_random_uuid();
create index refresh_tokens_family_active_idx
  on public.refresh_tokens(family_id)
  where revoked_at is null;

-- An idempotency key is valid only for the exact canonical request that first
-- used it. Legacy rows intentionally receive an impossible sentinel hash and
-- therefore fail closed on a future retry.
alter table public.sync_idempotency
  add column request_sha256 char(64);
update public.sync_idempotency
set request_sha256=repeat('0', 64)
where request_sha256 is null;
alter table public.sync_idempotency
  alter column request_sha256 set not null,
  add constraint sync_idempotency_request_sha256_format
    check (request_sha256 ~ '^[0-9a-f]{64}$');

-- Snapshot the exact device key that signed an offline revision. A later key
-- revocation must not make historical COSE evidence unverifiable.
alter table public.lot_revisions
  add column signer_user_id uuid references public.users(id) on delete restrict,
  add column signer_device_id uuid,
  add column signer_pubkey_ed25519 text,
  add constraint revision_signer_complete check (
    (signer_user_id is null and signer_device_id is null and signer_pubkey_ed25519 is null)
    or
    (signer_user_id is not null and signer_device_id is not null and signer_pubkey_ed25519 is not null)
  );
alter table public.lot_revisions
  add constraint revision_signer_device_fk
  foreign key (signer_user_id, signer_device_id)
  references public.user_device_keys(user_id, device_id) on delete restrict;
create index lot_revisions_signer_device_idx
  on public.lot_revisions(signer_user_id, signer_device_id)
  where signer_user_id is not null;

-- Signed revision contents remain immutable. Only the chain worker lifecycle
-- fields may change, and only through the explicit finality state machine.
drop trigger if exists lot_revisions_no_update_delete on public.lot_revisions;

create or replace function public.guard_revision_mutation()
returns trigger language plpgsql set search_path = '' as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'lot_revisions is strictly append-only' using errcode = '55000';
  end if;

  if (pg_catalog.to_jsonb(new) - array['state','anchor_tx_hash','anchor_block']::text[])
     is distinct from
     (pg_catalog.to_jsonb(old) - array['state','anchor_tx_hash','anchor_block']::text[]) then
    raise exception 'signed revision fields are immutable' using errcode = '55000';
  end if;

  if not (
    new.state = old.state
    or (old.state = 'QUEUED_FOR_ANCHOR' and new.state = 'ANCHOR_SUBMITTED')
    or (old.state = 'ANCHOR_SUBMITTED' and new.state in ('QUEUED_FOR_ANCHOR','ANCHORED_EFFECTIVE'))
  ) then
    raise exception 'invalid revision finality transition % -> %', old.state, new.state
      using errcode = '23514';
  end if;

  if new.state = 'QUEUED_FOR_ANCHOR'
     and (new.anchor_tx_hash is not null or new.anchor_block is not null) then
    raise exception 'queued revision cannot retain anchor metadata' using errcode = '23514';
  end if;
  if new.state = 'ANCHORED_EFFECTIVE'
     and (new.anchor_tx_hash is null or new.anchor_block is null) then
    raise exception 'effective revision requires transaction and block' using errcode = '23514';
  end if;
  return new;
end;
$$;

create trigger lot_revisions_no_update_delete
before update or delete on public.lot_revisions
for each row execute function public.guard_revision_mutation();

revoke all on function public.guard_revision_mutation() from public;

-- Weighbridge rows are accounting evidence: strict decimal grammar, coherent
-- mass, and the same append-only mutation protection as revisions/audit rows.
alter table public.weighbridge_events
  add constraint weighbridge_gross_decimal
    check (gross_kg ~ '^(0|[1-9][0-9]*)(\.[0-9]{1,3})?$') not valid,
  add constraint weighbridge_tare_decimal
    check (tare_kg ~ '^(0|[1-9][0-9]*)(\.[0-9]{1,3})?$') not valid,
  add constraint weighbridge_net_decimal
    check (net_kg ~ '^(0|[1-9][0-9]*)(\.[0-9]{1,3})?$') not valid,
  add constraint weighbridge_mass_coherent
    check (
      gross_kg::numeric > tare_kg::numeric
      and net_kg::numeric > 0
      and pg_catalog.abs((gross_kg::numeric - tare_kg::numeric) - net_kg::numeric) <= 1
    ) not valid;

alter table public.weighbridge_events
  validate constraint weighbridge_gross_decimal,
  validate constraint weighbridge_tare_decimal,
  validate constraint weighbridge_net_decimal,
  validate constraint weighbridge_mass_coherent;

create trigger weighbridge_events_no_update_delete
before update or delete on public.weighbridge_events
for each row execute function public.reject_immutable_mutation();
create trigger weighbridge_events_no_truncate
before truncate on public.weighbridge_events
for each statement execute function public.reject_immutable_mutation();

revoke update, delete, truncate on public.weighbridge_events from anon, authenticated;

create table public.notification_outbox (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id) on delete restrict,
  event_type text not null,
  channel text not null check (channel in ('RESEND_EMAIL','SENDSMS_MN')),
  recipient text not null,
  subject text not null,
  body text not null,
  payload_sha256 char(64) not null check (payload_sha256 ~ '^[0-9a-f]{64}$'),
  status text not null default 'PENDING'
    check (status in ('PENDING','PROCESSING','SENT','FAILED')),
  attempts integer not null default 0 check (attempts between 0 and 20),
  available_at timestamptz not null default now(),
  last_error text,
  created_at timestamptz not null default now(),
  sent_at timestamptz,
  unique (lot_id,event_type,channel,recipient,payload_sha256)
);
create index notification_outbox_pending_idx
  on public.notification_outbox(available_at,created_at)
  where status in ('PENDING','FAILED','PROCESSING');
alter table public.notification_outbox enable row level security;
revoke all on public.notification_outbox from anon, authenticated;

commit;
