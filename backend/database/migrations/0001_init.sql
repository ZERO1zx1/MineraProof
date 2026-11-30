begin;

create extension if not exists pgcrypto;

do $$
begin
  if not exists (select 1 from pg_roles where rolname = 'anon') then create role anon nologin; end if;
  if not exists (select 1 from pg_roles where rolname = 'authenticated') then create role authenticated nologin; end if;
  if not exists (select 1 from pg_namespace where nspname = 'auth') then
    execute 'create schema auth';
    execute $fn$create function auth.uid() returns uuid language sql stable as 'select nullif(current_setting(''request.jwt.claim.sub'', true), '''')::uuid'$fn$;
    execute $fn$create function auth.jwt() returns jsonb language sql stable as 'select coalesce(nullif(current_setting(''request.jwt.claims'', true), '''')::jsonb, ''{}''::jsonb)'$fn$;
  end if;
end;
$$;

create type public.org_type as enum ('MINE','TRANSPORT','ENERGY','LAB','BUYER_CUSTOMS','REGULATOR');
create type public.app_role as enum ('MINE_OPERATOR','DRIVER','ENERGY_PROVIDER','LAB_AUDITOR','CUSTOMS_BUYER','SECURITY_ADMIN');
create type public.revision_state as enum ('DRAFT','SIGNED_PENDING_SYNC','QUEUED_FOR_ANCHOR','ANCHOR_SUBMITTED','ANCHORED_EFFECTIVE','SUPERSEDED','REVOKED');
create type public.lot_status as enum ('DRAFT','SIGNED_PENDING_SYNC','QUEUED_FOR_ANCHOR','ANCHOR_SUBMITTED','ANCHORED_EFFECTIVE','DISPUTED','VOIDED');

create table public.organizations (
  id uuid primary key default gen_random_uuid(),
  did text unique not null check (did like 'did:web:%'),
  name text not null,
  org_type public.org_type not null,
  mrpam_reg_no text,
  accreditation_id text,
  active_pubkey_ed25519 text not null,
  key_version integer not null default 1 check (key_version > 0),
  created_at timestamptz not null default now()
);

create table public.org_key_history (
  id uuid primary key default gen_random_uuid(),
  org_id uuid not null references public.organizations(id),
  key_version integer not null check (key_version > 0),
  pubkey_ed25519 text not null,
  valid_from timestamptz not null,
  revoked_at timestamptz,
  revoke_reason text,
  unique (org_id, key_version)
);

create table public.users (
  id uuid primary key default gen_random_uuid(),
  org_id uuid references public.organizations(id),
  email text unique,
  phone_e164 text unique check (phone_e164 is null or phone_e164 ~ '^\+976[689][0-9]{7}$'),
  password_phc text not null,
  full_name text not null,
  vehicle_plate text,
  device_pubkey_ed25519 text,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  check (email is not null or phone_e164 is not null)
);

create table public.user_roles (
  user_id uuid primary key references public.users(id) on delete restrict,
  role public.app_role not null,
  assigned_by uuid references public.users(id),
  assigned_at timestamptz not null default now()
);

create table public.lots (
  id uuid primary key default gen_random_uuid(),
  lot_code text unique not null check (lot_code ~ '^MN-[A-Z]{2}-[0-9]{4}-[0-9]{4}$'),
  org_id uuid not null references public.organizations(id),
  driver_user_id uuid references public.users(id),
  mv_license text not null check (mv_license ~ '^MV-[0-9]{4,}$'),
  concession_geojson jsonb not null,
  seal_uid_ntag424 text unique,
  seal_last_ctr integer not null default 0 check (seal_last_ctr between 0 and 16777215),
  latest_revision integer not null default 0 check (latest_revision >= 0),
  effective_revision integer not null default 0 check (effective_revision >= 0),
  status public.lot_status not null default 'DRAFT',
  curr_hash char(64) not null check (curr_hash ~ '^[0-9a-f]{64}$'),
  commercial_price_enc bytea,
  is_synthetic boolean not null default false,
  created_at timestamptz not null default now(),
  check (effective_revision <= latest_revision)
);

create table public.lot_revisions (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id),
  rev_num integer not null check (rev_num >= 0),
  prev_jcs_hash char(64) not null check (prev_jcs_hash ~ '^[0-9a-f]{64}$'),
  jcs_sha256 char(64) not null check (jcs_sha256 ~ '^[0-9a-f]{64}$'),
  net_weight_t text not null,
  cu_grade_pct text,
  moisture_pct text,
  irec_cert_id text,
  scope2_tco2_per_t text,
  lab_pdf_sha256 char(64) check (lab_pdf_sha256 is null or lab_pdf_sha256 ~ '^[0-9a-f]{64}$'),
  wrapped_dek bytea not null,
  kek_version integer not null check (kek_version > 0),
  nonce_12b bytea not null check (octet_length(nonce_12b) = 12),
  ciphertext_uri text not null,
  mine_sig text not null,
  energy_sig text,
  lab_sig text,
  anchor_tx_hash text,
  anchor_block bigint,
  state public.revision_state not null,
  created_at timestamptz not null default now(),
  unique (lot_id, rev_num)
);

create table public.gps_checkpoints (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id),
  driver_user_id uuid not null references public.users(id),
  lat double precision not null check (lat between -90 and 90),
  lon double precision not null check (lon between -180 and 180),
  accuracy_m real not null check (accuracy_m >= 0),
  recorded_at_utc timestamptz not null,
  synced_at_utc timestamptz not null default now(),
  inside_corridor boolean,
  device_sig text not null
);

create table public.audit_logs (
  chain_id text not null,
  seq bigint not null check (seq > 0),
  created_at timestamptz not null default now(),
  actor_id uuid,
  role text not null,
  event_type text not null,
  lot_id uuid references public.lots(id),
  rev_num integer,
  source_client text not null check (source_client in ('ANDROID_APK','TAURI_DESKTOP','WEB_PORTAL','CHAIN_WORKER','SYSTEM')),
  prev_hash char(64) not null check (prev_hash ~ '^[0-9a-f]{64}$'),
  curr_hash char(64) not null check (curr_hash ~ '^[0-9a-f]{64}$'),
  payload_jcs_sha256 char(64) not null check (payload_jcs_sha256 ~ '^[0-9a-f]{64}$'),
  sig_valid boolean not null,
  primary key (chain_id, seq),
  unique (chain_id, prev_hash)
);

create table public.sync_idempotency (
  device_id uuid not null,
  idempotency_key uuid not null,
  status_code integer not null,
  response_json jsonb not null,
  created_at timestamptz not null default now(),
  primary key (device_id, idempotency_key)
);

create table public.sync_conflicts (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id),
  device_id uuid not null,
  expected_parent_hash char(64) not null,
  server_head_hash char(64) not null,
  rejected_payload jsonb not null,
  resolved_at timestamptz,
  resolved_by uuid references public.users(id)
);

create table public.otp_challenges (
  id uuid primary key default gen_random_uuid(),
  channel text not null check (channel in ('RESEND_EMAIL','SENDSMS_MN')),
  target_hash char(64) not null,
  otp_hash text not null,
  attempts integer not null default 0 check (attempts between 0 and 3),
  expires_at timestamptz not null,
  consumed_at timestamptz
);

create table public.remote_auth_sessions (
  jti uuid primary key default gen_random_uuid(),
  desktop_fingerprint char(43) not null,
  desktop_pubkey text not null,
  match_code char(3) not null check (match_code ~ '^[0-9]{3}$'),
  desktop_ip inet,
  desktop_os text,
  status text not null check (status in ('PENDING','APPROVED','CONSUMED','EXPIRED')),
  expires_at timestamptz not null,
  consumed_at timestamptz
);

create table public.lot_messages (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id),
  rev_num integer not null check (rev_num >= 0),
  sender_user_id uuid references public.users(id),
  sender_role text not null,
  message_type text not null check (message_type in ('USER','SYSTEM_EVENT','ESCALATION')),
  body_enc bytea not null,
  body_sha256 char(64) not null check (body_sha256 ~ '^[0-9a-f]{64}$'),
  created_at timestamptz not null default now()
);
create index lot_messages_lot_revision_created_idx on public.lot_messages(lot_id, rev_num, created_at);

create table public.lot_contracts (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid unique not null references public.lots(id),
  contract_ref_code text unique not null,
  seller_org_id uuid not null references public.organizations(id),
  buyer_org_id uuid not null references public.organizations(id),
  contract_pdf_sha256 char(64),
  terms_enc bytea not null,
  terms_jcs_sha256 char(64) not null,
  seller_sig text not null,
  buyer_sig text,
  status text not null check (status in ('DRAFT','ACTIVE','FULFILLED','DISPUTED','VOIDED')),
  created_at timestamptz not null default now()
);

create table public.contract_milestones (
  id uuid primary key default gen_random_uuid(),
  contract_id uuid not null references public.lot_contracts(id),
  lot_id uuid not null references public.lots(id),
  assigned_role public.app_role not null,
  assigned_user_id uuid references public.users(id),
  milestone_code text not null check (milestone_code in ('LOT_SEALED','GPS_TRANSIT_VERIFIED','IREC_ATTACHED','ASSAY_SIGNED','EXPORT_GATE_CLEARED')),
  due_at_utc timestamptz,
  completed_at_utc timestamptz,
  evidence_sig_hash char(64),
  status text not null check (status in ('PENDING','IN_PROGRESS','COMPLETED','OVERDUE','DISPUTED')),
  unique (contract_id, milestone_code)
);

create or replace function public.reject_immutable_mutation()
returns trigger language plpgsql set search_path = '' as $$
begin
  raise exception '% is strictly append-only', tg_table_name using errcode = '55000';
end;
$$;

create trigger audit_logs_no_update_delete
before update or delete on public.audit_logs
for each row execute function public.reject_immutable_mutation();
create trigger audit_logs_no_truncate
before truncate on public.audit_logs
for each statement execute function public.reject_immutable_mutation();

create trigger lot_revisions_no_update_delete
before update or delete on public.lot_revisions
for each row execute function public.reject_immutable_mutation();
create trigger lot_revisions_no_truncate
before truncate on public.lot_revisions
for each statement execute function public.reject_immutable_mutation();

create or replace function public.append_audit_log(
  p_chain_id text,
  p_actor_id uuid,
  p_role text,
  p_event_type text,
  p_lot_id uuid,
  p_rev_num integer,
  p_source_client text,
  p_payload_jcs_sha256 char(64),
  p_sig_valid boolean
) returns public.audit_logs
language plpgsql security definer set search_path = '' as $$
declare
  v_prev_hash char(64);
  v_seq bigint;
  v_created_at timestamptz := clock_timestamp();
  v_curr_hash char(64);
  v_row public.audit_logs;
begin
  perform pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('audit_chain:' || p_chain_id));
  select a.curr_hash, a.seq + 1 into v_prev_hash, v_seq
  from public.audit_logs a where a.chain_id = p_chain_id order by a.seq desc limit 1;
  v_prev_hash := coalesce(v_prev_hash, repeat('0', 64));
  v_seq := coalesce(v_seq, 1);
  v_curr_hash := encode(public.digest(v_prev_hash || v_seq::text || v_created_at::text || coalesce(p_actor_id::text, '') || p_event_type || p_payload_jcs_sha256, 'sha256'), 'hex');
  insert into public.audit_logs (
    chain_id, seq, created_at, actor_id, role, event_type, lot_id, rev_num,
    source_client, prev_hash, curr_hash, payload_jcs_sha256, sig_valid
  ) values (
    p_chain_id, v_seq, v_created_at, p_actor_id, p_role, p_event_type, p_lot_id, p_rev_num,
    p_source_client, v_prev_hash, v_curr_hash, p_payload_jcs_sha256, p_sig_valid
  ) returning * into v_row;
  return v_row;
end;
$$;

create or replace function public.bootstrap_first_admin(
  p_token text,
  p_email text,
  p_phone text,
  p_password_phc text,
  p_full_name text
) returns uuid
language plpgsql security definer set search_path = '' as $$
declare
  v_expected text := current_setting('app.bootstrap_token', true);
  v_user_id uuid;
begin
  perform pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('bootstrap_first_admin'));
  if exists (select 1 from public.user_roles where role = 'SECURITY_ADMIN') then
    raise exception 'ALREADY_BOOTSTRAPPED' using errcode = '42501';
  end if;
  if v_expected is null or encode(public.digest(p_token, 'sha256'), 'hex') <> encode(public.digest(v_expected, 'sha256'), 'hex') then
    raise exception 'INVALID_BOOTSTRAP_TOKEN' using errcode = '28000';
  end if;
  insert into public.users (email, phone_e164, password_phc, full_name)
  values (p_email, p_phone, p_password_phc, p_full_name) returning id into v_user_id;
  insert into public.user_roles (user_id, role, assigned_by) values (v_user_id, 'SECURITY_ADMIN', v_user_id);
  perform public.append_audit_log('security', v_user_id, 'SECURITY_ADMIN', 'FIRST_ADMIN_BOOTSTRAPPED', null, null, 'SYSTEM', encode(public.digest(v_user_id::text, 'sha256'), 'hex')::char(64), true);
  return v_user_id;
end;
$$;

revoke all on public.user_roles, public.audit_logs, public.org_key_history from anon, authenticated;
revoke update, delete, truncate on public.lot_revisions from anon, authenticated;

alter table public.organizations enable row level security;
alter table public.users enable row level security;
alter table public.user_roles enable row level security;
alter table public.lots enable row level security;
alter table public.lot_revisions enable row level security;
alter table public.gps_checkpoints enable row level security;
alter table public.lot_contracts enable row level security;
alter table public.contract_milestones enable row level security;
alter table public.lot_messages enable row level security;

create policy organizations_authenticated_read on public.organizations
for select to authenticated using (true);

create policy users_self_or_admin_read on public.users
for select to authenticated using (
  id = (select auth.uid()) or (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
);

create policy lots_role_read on public.lots
for select to authenticated using (
  (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
  or org_id::text = (select auth.jwt()->>'org_id')
  or driver_user_id = (select auth.uid())
  or (select auth.jwt()->>'role') in ('ENERGY_PROVIDER','LAB_AUDITOR','CUSTOMS_BUYER')
);

create policy lots_mine_insert on public.lots
for insert to authenticated with check (
  (select auth.jwt()->>'role') = 'MINE_OPERATOR'
  and org_id::text = (select auth.jwt()->>'org_id')
  and is_synthetic = false
);

create policy revisions_role_read on public.lot_revisions
for select to authenticated using (
  exists (select 1 from public.lots l where l.id = lot_id)
);

create policy gps_assigned_read on public.gps_checkpoints
for select to authenticated using (
  driver_user_id = (select auth.uid()) or (select auth.jwt()->>'role') in ('MINE_OPERATOR','SECURITY_ADMIN','CUSTOMS_BUYER')
);

create policy gps_assigned_insert on public.gps_checkpoints
for insert to authenticated with check (
  driver_user_id = (select auth.uid()) and (select auth.jwt()->>'role') = 'DRIVER'
);

create policy contracts_parties_read on public.lot_contracts
for select to authenticated using (
  (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
  or (
    (select auth.jwt()->>'role') in ('MINE_OPERATOR','CUSTOMS_BUYER')
    and (select auth.jwt()->>'org_id') in (seller_org_id::text, buyer_org_id::text)
  )
);

create policy milestones_assigned_read on public.contract_milestones
for select to authenticated using (
  (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
  or assigned_role::text = (select auth.jwt()->>'role')
  or assigned_user_id = (select auth.uid())
  or (select auth.jwt()->>'role') in ('MINE_OPERATOR','CUSTOMS_BUYER')
);

create policy lot_messages_authorized_read on public.lot_messages
for select to authenticated using (
  exists (
    select 1 from public.lots l
    where l.id = lot_id
      and (
        (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
        or l.org_id::text = (select auth.jwt()->>'org_id')
        or l.driver_user_id = (select auth.uid())
        or (select auth.jwt()->>'role') in ('ENERGY_PROVIDER','LAB_AUDITOR','CUSTOMS_BUYER')
      )
  )
);

create view public.public_passport_view with (security_invoker = true) as
select
  l.lot_code,
  l.mv_license,
  l.effective_revision,
  l.status,
  r.lab_pdf_sha256,
  r.irec_cert_id,
  r.anchor_tx_hash,
  count(m.id) filter (where m.status = 'COMPLETED')::integer as completed_milestones,
  count(m.id)::integer as total_milestones
from public.lots l
left join public.lot_revisions r on r.lot_id = l.id and r.rev_num = l.effective_revision
left join public.contract_milestones m on m.lot_id = l.id
group by l.id, r.lab_pdf_sha256, r.irec_cert_id, r.anchor_tx_hash;

create view public.driver_lots_view with (security_invoker = true) as
select id, lot_code, mv_license, concession_geojson, seal_uid_ntag424,
       latest_revision, effective_revision, status, curr_hash
from public.lots
where driver_user_id = (select auth.uid());

comment on column public.lot_revisions.net_weight_t is 'Precision-bearing decimal encoded as text for RFC 8785 parity';
comment on column public.lots.is_synthetic is 'Must remain false in production; fixtures live outside migrations';

commit;
