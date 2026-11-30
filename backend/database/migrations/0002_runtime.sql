begin;

create table public.revision_payloads (
  revision_id uuid primary key references public.lot_revisions(id),
  aad_jcs jsonb not null,
  ciphertext bytea not null,
  created_at timestamptz not null default now()
);

create table public.export_decisions (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id),
  rev_num integer not null,
  buyer_user_id uuid not null references public.users(id),
  decision text not null check (decision in ('APPROVE','HOLD','BLOCK')),
  reason_code text not null,
  note text,
  buyer_sig text not null,
  created_at timestamptz not null default now()
);

create table public.refresh_tokens (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.users(id),
  token_hash char(64) unique not null,
  expires_at timestamptz not null,
  consumed_at timestamptz,
  revoked_at timestamptz,
  created_at timestamptz not null default now()
);

alter table public.otp_challenges add column user_id uuid references public.users(id);
alter table public.otp_challenges add column delivery_status text not null default 'PENDING'
  check (delivery_status in ('PENDING','SENT','FAILED'));

alter table public.revision_payloads enable row level security;
alter table public.export_decisions enable row level security;
alter table public.refresh_tokens enable row level security;

create policy revision_payloads_authorized_read on public.revision_payloads
for select to authenticated using (
  exists (
    select 1
    from public.lot_revisions r
    join public.lots l on l.id = r.lot_id
    where r.id = revision_id
      and (
        (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
        or l.org_id::text = (select auth.jwt()->>'org_id')
        or (select auth.jwt()->>'role') in ('LAB_AUDITOR','CUSTOMS_BUYER')
      )
  )
);

create policy export_decisions_authorized_read on public.export_decisions
for select to authenticated using (
  buyer_user_id = (select auth.uid())
  or (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
  or exists (select 1 from public.lots l where l.id = lot_id and l.org_id::text = (select auth.jwt()->>'org_id'))
);

revoke all on public.refresh_tokens from anon, authenticated;
revoke insert, update, delete on public.revision_payloads, public.export_decisions from anon, authenticated;

commit;
