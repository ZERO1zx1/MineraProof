begin;

create table public.user_device_keys (
  user_id uuid not null references public.users(id) on delete restrict,
  device_id uuid not null,
  pubkey_ed25519 text not null,
  registered_at timestamptz not null default now(),
  last_seen_at timestamptz not null default now(),
  revoked_at timestamptz,
  revoke_reason text,
  primary key (user_id, device_id)
);

alter table public.sync_conflicts
  add column resolution_code text
    check (resolution_code is null or resolution_code in ('SUPERSEDED_LOCAL','RETRY_AS_NEW_REVISION','INVALID_MUTATION')),
  add column resolution_note text;

alter table public.user_device_keys enable row level security;
create policy user_device_keys_self_or_admin_read on public.user_device_keys
for select to authenticated using (
  user_id = (select auth.uid())
  or (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
);

revoke update, delete, truncate on public.user_device_keys from anon, authenticated;

commit;
