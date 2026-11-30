begin;

create table public.ntag_sdm_keys (
  uid_hex char(14) primary key check (uid_hex ~ '^[0-9A-F]{14}$'),
  key_ciphertext bytea not null,
  key_nonce_12b bytea not null check (octet_length(key_nonce_12b) = 12),
  profile text not null check (profile in ('PLAIN_UID_COUNTER_EMPTY_INPUT')),
  last_read_ctr integer not null default -1 check (last_read_ctr between -1 and 16777215),
  active boolean not null default true,
  provisioned_by uuid not null references public.users(id),
  provisioned_at timestamptz not null default now()
);

alter table public.ntag_sdm_keys enable row level security;
revoke all on public.ntag_sdm_keys from anon, authenticated;
create index ntags_active_uid_idx on public.ntag_sdm_keys(uid_hex) where active;
create index ntags_provisioned_by_idx on public.ntag_sdm_keys(provisioned_by);

commit;
